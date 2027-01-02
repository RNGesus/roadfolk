// Linux windowing, EGL context lifecycle and OpenGL ES 3 calls for `namespace platform`.
// No game logic lives here: every function is one OS or GPU operation. The Blood side of the ABI
// is `extern service Gpu` in gpu.blood; the @repr(C) structs there mirror the ones below.
//
// State is thread-local, one context per thread, because an EGL context is current on one thread.
#define _GNU_SOURCE
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl32.h>
#include <X11/XKBlib.h>
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/Xresource.h>
#include <X11/Xutil.h>
#include <X11/keysym.h>
#include <dlfcn.h>
#include <locale.h>
#include <poll.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

// ---------------------------------------------------------------- ABI (mirrored in Blood)

enum { ERR_NONE, ERR_DISPLAY, ERR_CONTEXT, ERR_SOFTWARE, ERR_SHADER, ERR_ARGUMENT, ERR_GL };

enum {
    EV_KEY_DOWN = 1, EV_KEY_UP, EV_CHAR, EV_MOUSE_MOVE, EV_MOUSE_DOWN, EV_MOUSE_UP, EV_WHEEL,
    EV_RESIZE, EV_FOCUS, EV_CLOSE
};

typedef struct { uint32_t kind, code; float x, y; } RfEvent;
typedef struct { uint32_t location, components, format, offset; } RfAttribute;

_Static_assert(sizeof(size_t) == 8, "Blood slice lengths are 64-bit");
_Static_assert(sizeof(RfEvent) == 16 && sizeof(RfAttribute) == 16, "flat ABI structs");

// ---------------------------------------------------------------- State

enum { MAX_ATTRIBUTES = 8, MAX_LAYOUTS = 32, TEXTURE_UNITS = 8, EVENT_CAPACITY = 256 };
// Uploads bind here, so they never disturb the units 0..7 a frame has set up.
enum { SCRATCH_UNIT = GL_TEXTURE0 + TEXTURE_UNITS };
enum { FORMAT_F32, FORMAT_U8, FORMAT_UNORM8 };

typedef struct {
    uint32_t stride, count;
    RfAttribute attributes[MAX_ATTRIBUTES];
    GLuint stream_vao;
} Layout;

typedef struct {
    GLuint vbo, vao;
    uint32_t layout, dynamic;
    size_t bytes;
} VertexBuffer;

typedef struct {
    GLuint ibo;
    uint32_t wide, dynamic;
    size_t count;
} IndexBuffer;

// `draw_fbo` is rendered into; `sample_fbo` owns the texture. They differ only with MSAA.
typedef struct {
    GLuint draw_fbo, sample_fbo, texture, color_rb, depth_rb;
    int width, height, samples;
} Target;

typedef struct { void *items; uint32_t len, cap; } Table;

// A streaming buffer: written front to back unsynchronized, orphaned when full.
typedef struct { GLuint name; size_t size, at; } Ring;

typedef struct {
    int open, software;
    EGLDisplay egl;
    EGLContext context;
    EGLSurface surface;
    int owns_display;

    Display *x11;
    Window window;
    XIM xim;
    XIC xic;
    Atom wm_delete;
    Atom atom_clipboard, atom_utf8, atom_targets, atom_incr, atom_pasted;
    char *clipboard; // What rf_clipboard_set offers other programs.
    size_t clipboard_len;
    Colormap colormap;
    int width, height;
    float dpi;
    uint32_t pressed[512 / 32];
    RfEvent events[EVENT_CAPACITY];
    uint32_t event_head, event_len;

    Target screen; // index 0: the window, or the headless backing store
    uint32_t bound;
    Table targets, vertex_buffers, index_buffers;
    Layout layouts[MAX_LAYOUTS];
    uint32_t layout_count;
    Ring vertices, indices;
    GLuint program, white;
    GLboolean depth_write;
    GLint max_samples, max_texture, max_fragment_uniforms;
    uint64_t draw_calls, triangles;

    GLenum gl_error;
} State;

static _Thread_local State g;
// Outlives the state so a failed init can still explain itself.
static _Thread_local uint32_t error_kind;
static _Thread_local char error_text[8192];

__attribute__((format(printf, 2, 3)))
static int fail(uint32_t kind, const char *format, ...) {
    va_list args;
    va_start(args, format);
    vsnprintf(error_text, sizeof error_text, format, args);
    va_end(args);
    error_kind = kind;
    return 0;
}

uint32_t rf_error_kind(void) { return error_kind; }

static size_t copy_text(const char *text, char *out, size_t cap) {
    size_t len = text ? strlen(text) : 0;
    if (len > cap) len = cap;
    if (len) memcpy(out, text, len);
    return len;
}

size_t rf_error_text(char *out, size_t cap) { return copy_text(error_text, out, cap); }

// Keeps the first pending GL error for rf_check and leaves the GL queue empty.
static void drain_gl(void) {
    // Bounded: a lost context may report the same error forever.
    for (int i = 0; i < 16; i++) {
        GLenum e = glGetError();
        if (e == GL_NO_ERROR) return;
        if (!g.gl_error) g.gl_error = e;
    }
}

static const char *gl_error_name(GLenum e) {
    switch (e) {
    case GL_INVALID_ENUM: return "GL_INVALID_ENUM";
    case GL_INVALID_VALUE: return "GL_INVALID_VALUE";
    case GL_INVALID_OPERATION: return "GL_INVALID_OPERATION";
    case GL_INVALID_FRAMEBUFFER_OPERATION: return "GL_INVALID_FRAMEBUFFER_OPERATION";
    case GL_OUT_OF_MEMORY: return "GL_OUT_OF_MEMORY";
    default: return "unknown GL error";
    }
}

// True when the GL calls since the last drain_gl succeeded.
static int gl_ok(const char *what) {
    GLenum e = glGetError();
    if (e == GL_NO_ERROR) return 1;
    drain_gl();
    return fail(ERR_GL, "%s: %s", what, gl_error_name(e));
}

// Reports the first GL error since the previous check. 1 = clean.
int32_t rf_check(void) {
    if (!g.open) return fail(ERR_ARGUMENT, "no context is open on this thread");
    drain_gl();
    GLenum e = g.gl_error;
    g.gl_error = GL_NO_ERROR;
    return e == GL_NO_ERROR ? 1 : fail(ERR_GL, "%s", gl_error_name(e));
}

// Handles are index + 1; every item starts with a GLuint that is 0 when the slot is free.
static void *table_get(Table *t, size_t size, uint32_t handle) {
    if (handle == 0 || handle > t->len) return NULL;
    char *item = (char *)t->items + (handle - 1) * size;
    return *(GLuint *)item ? item : NULL;
}

static uint32_t table_add(Table *t, size_t size, const void *item) {
    uint32_t i = 0;
    while (i < t->len && *(GLuint *)((char *)t->items + i * size)) i++;
    if (i == t->cap) {
        uint32_t cap = t->cap ? t->cap * 2 : 64;
        void *grown = realloc(t->items, cap * size);
        if (!grown) { fail(ERR_GL, "out of memory"); return 0; }
        t->items = grown;
        t->cap = cap;
    }
    if (i == t->len) t->len++;
    memcpy((char *)t->items + i * size, item, size);
    return i + 1;
}

#define TARGET(handle) ((Target *)table_get(&g.targets, sizeof(Target), handle))
#define VERTICES(handle) ((VertexBuffer *)table_get(&g.vertex_buffers, sizeof(VertexBuffer), handle))
#define INDICES(handle) ((IndexBuffer *)table_get(&g.index_buffers, sizeof(IndexBuffer), handle))

static Target *target_of(uint32_t handle) { return handle ? TARGET(handle) : &g.screen; }

// ---------------------------------------------------------------- Context

static int has_extension(const char *list, const char *name) {
    size_t n = strlen(name);
    for (const char *p = list; p && (p = strstr(p, name)); p += n)
        if ((p == list || p[-1] == ' ') && (p[n] == ' ' || !p[n])) return 1;
    return 0;
}

static int is_software(const char *renderer) {
    return !renderer || strstr(renderer, "llvmpipe") || strstr(renderer, "softpipe") ||
           strstr(renderer, "swrast") || strstr(renderer, "SwiftShader");
}

static EGLContext create_context(EGLDisplay egl, EGLConfig config) {
    static const EGLint minors[] = {2, 0};
    for (int i = 0; i < 2; i++) {
        EGLint attributes[] = {EGL_CONTEXT_MAJOR_VERSION, 3, EGL_CONTEXT_MINOR_VERSION, minors[i], EGL_NONE};
        EGLContext c = eglCreateContext(egl, config, EGL_NO_CONTEXT, attributes);
        if (c != EGL_NO_CONTEXT) return c;
    }
    return EGL_NO_CONTEXT;
}

static uint32_t add_layout(uint32_t stride, const RfAttribute *attributes, size_t count) {
    Layout *l = &g.layouts[g.layout_count];
    l->stride = stride;
    l->count = (uint32_t)count;
    memcpy(l->attributes, attributes, count * sizeof *attributes);
    glGenVertexArrays(1, &l->stream_vao);
    glBindVertexArray(l->stream_vao);
    for (size_t i = 0; i < count; i++) glEnableVertexAttribArray(attributes[i].location);
    return g.layout_count++;
}

// Points the bound VAO's attributes at `base` bytes into the bound GL_ARRAY_BUFFER.
static void point_attributes(const Layout *l, size_t base) {
    for (uint32_t i = 0; i < l->count; i++) {
        const RfAttribute *a = &l->attributes[i];
        glVertexAttribPointer(a->location, (GLint)a->components,
                              a->format == FORMAT_F32 ? GL_FLOAT : GL_UNSIGNED_BYTE,
                              a->format == FORMAT_UNORM8, (GLsizei)l->stride,
                              (const void *)(uintptr_t)(base + a->offset));
    }
}

static void ring_resize(Ring *r, GLenum kind, size_t size) {
    if (!r->name) glGenBuffers(1, &r->name);
    glBindBuffer(kind, r->name);
    glBufferData(kind, (GLsizeiptr)size, NULL, GL_STREAM_DRAW);
    r->size = size;
    r->at = 0;
}

// The GL objects and default state every context starts with.
static void setup_gl(void) {
    glGetIntegerv(GL_MAX_SAMPLES, &g.max_samples);
    glGetIntegerv(GL_MAX_TEXTURE_SIZE, &g.max_texture);
    glGetIntegerv(GL_MAX_FRAGMENT_UNIFORM_VECTORS, &g.max_fragment_uniforms);
    // Layouts 0..2 are Vertex, LitVertex and FloatVertex in vertex.blood.
    static const RfAttribute color[] = {{0, 3, FORMAT_F32, 0}, {1, 2, FORMAT_F32, 12}, {2, 4, FORMAT_U8, 20}};
    static const RfAttribute lit[] = {{0, 3, FORMAT_F32, 0}, {1, 2, FORMAT_F32, 12}, {2, 4, FORMAT_U8, 20}, {3, 4, FORMAT_F32, 24}};
    static const RfAttribute floats[] = {{0, 3, FORMAT_F32, 0}, {1, 2, FORMAT_F32, 12}, {2, 4, FORMAT_F32, 20}};
    add_layout(24, color, 3);
    add_layout(40, lit, 4);
    add_layout(36, floats, 3);
    glBindVertexArray(0);
    ring_resize(&g.vertices, GL_ARRAY_BUFFER, 4u << 20);
    ring_resize(&g.indices, GL_ELEMENT_ARRAY_BUFFER, 1u << 20);
    // What a shader reads from an attribute the layout does not have.
    glVertexAttrib4f(2, 255.f, 255.f, 255.f, 255.f);
    glVertexAttrib4f(3, 0.f, 0.f, 0.f, 0.f);
    glVertexAttrib4f(4, 0.f, 0.f, 0.f, 0.f);
    static const uint8_t white[4] = {255, 255, 255, 255};
    glGenTextures(1, &g.white);
    glActiveTexture(SCRATCH_UNIT);
    glBindTexture(GL_TEXTURE_2D, g.white);
    glTexStorage2D(GL_TEXTURE_2D, 1, GL_RGBA8, 1, 1);
    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, white);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    glDepthFunc(GL_LEQUAL);
    glDisable(GL_DITHER);
    glDepthMask(GL_FALSE);
    g.depth_write = GL_FALSE;
    g.open = 1;
}

void rf_close(void) {
    if (g.egl) {
        eglMakeCurrent(g.egl, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        // Destroying the context frees every GL object: nothing shares with it.
        if (g.context) eglDestroyContext(g.egl, g.context);
        if (g.surface) eglDestroySurface(g.egl, g.surface);
        // The surfaceless display is shared by the whole process, so only a window's is ended.
        if (g.owns_display) eglTerminate(g.egl);
    }
    if (g.x11) {
        if (g.xic) XDestroyIC(g.xic);
        if (g.xim) XCloseIM(g.xim);
        if (g.window) XDestroyWindow(g.x11, g.window);
        if (g.colormap) XFreeColormap(g.x11, g.colormap);
        XCloseDisplay(g.x11);
    }
    free(g.clipboard);
    free(g.targets.items);
    free(g.vertex_buffers.items);
    free(g.index_buffers.items);
    memset(&g, 0, sizeof g);
}

// Makes a surfaceless ES 3 context current on `egl`, or explains why it can't.
static int try_headless(EGLDisplay egl, const char *name, int allow_software) {
    if (egl == EGL_NO_DISPLAY || !eglInitialize(egl, NULL, NULL))
        return fail(ERR_DISPLAY, "%s: no EGL display (0x%x)", name, eglGetError());
    eglBindAPI(EGL_OPENGL_ES_API);
    const char *extensions = eglQueryString(egl, EGL_EXTENSIONS);
    if (!has_extension(extensions, "EGL_KHR_surfaceless_context"))
        return fail(ERR_CONTEXT, "%s: EGL_KHR_surfaceless_context is missing", name);
    EGLConfig config = EGL_NO_CONFIG_KHR;
    if (!has_extension(extensions, "EGL_KHR_no_config_context")) {
        EGLint want[] = {EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT, EGL_SURFACE_TYPE, 0, EGL_NONE};
        EGLint found = 0;
        if (!eglChooseConfig(egl, want, &config, 1, &found) || !found)
            return fail(ERR_CONTEXT, "%s: no OpenGL ES 3 config", name);
    }
    EGLContext context = create_context(egl, config);
    if (context == EGL_NO_CONTEXT || !eglMakeCurrent(egl, EGL_NO_SURFACE, EGL_NO_SURFACE, context)) {
        int code = eglGetError();
        if (context != EGL_NO_CONTEXT) eglDestroyContext(egl, context);
        return fail(ERR_CONTEXT, "%s: no OpenGL ES 3 context (0x%x)", name, code);
    }
    const char *renderer = (const char *)glGetString(GL_RENDERER);
    int software = is_software(renderer);
    if (software && !allow_software) {
        fail(ERR_SOFTWARE, "%s: software renderer refused: %s", name, renderer ? renderer : "?");
        eglMakeCurrent(egl, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        eglDestroyContext(egl, context);
        return 0;
    }
    g.egl = egl;
    g.context = context;
    g.software = software;
    return 1;
}

static int make_target(Target *t, int width, int height, int with_depth, int samples, int linear);

int32_t rf_init_headless(uint32_t width, uint32_t height, uint32_t allow_software) {
    if (g.open) return fail(ERR_ARGUMENT, "a context is already open on this thread");
    if (!width || !height || width > 16384 || height > 16384)
        return fail(ERR_ARGUMENT, "bad size %ux%u", width, height);
    int ok = try_headless(eglGetPlatformDisplay(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, NULL),
                          "surfaceless", (int)allow_software);
    if (!ok) {
        // Without the Mesa platform, or when it picked a CPU renderer, ask each device in turn.
        // The first failure is the one worth reporting if no device works either.
        uint32_t kind = error_kind;
        char text[512];
        snprintf(text, sizeof text, "%.511s", error_text);
        PFNEGLQUERYDEVICESEXTPROC query = (PFNEGLQUERYDEVICESEXTPROC)(void (*)(void))eglGetProcAddress("eglQueryDevicesEXT");
        EGLDeviceEXT devices[16];
        EGLint count = 0;
        if (query && has_extension(eglQueryString(EGL_NO_DISPLAY, EGL_EXTENSIONS), "EGL_EXT_platform_device"))
            query(16, devices, &count);
        for (EGLint i = 0; i < count && !ok; i++)
            ok = try_headless(eglGetPlatformDisplay(EGL_PLATFORM_DEVICE_EXT, devices[i], NULL), "device", (int)allow_software);
        if (!ok) return fail(kind, "%s", text);
    }
    g.dpi = 1.f;
    g.width = (int)width;
    g.height = (int)height;
    setup_gl();
    if (!make_target(&g.screen, g.width, g.height, 1, 1, 1)) { rf_close(); return 0; }
    glBindFramebuffer(GL_FRAMEBUFFER, g.screen.draw_fbo);
    glViewport(0, 0, g.width, g.height);
    glClearColor(0.f, 0.f, 0.f, 0.f);
    glClear(GL_COLOR_BUFFER_BIT);
    return 1;
}

static float system_dpi(Display *x11) {
    // Desktops publish their scale as the Xft.dpi resource; 96 is 1x.
    float dpi = 96.f;
    char *resources = XResourceManagerString(x11);
    if (resources) {
        XrmInitialize();
        XrmDatabase db = XrmGetStringDatabase(resources);
        char *type = NULL;
        XrmValue value;
        if (db && XrmGetResource(db, "Xft.dpi", "Xft.Dpi", &type, &value) && value.addr) {
            float v = strtof(value.addr, NULL);
            if (v > 0.f) dpi = v;
        }
        if (db) XrmDestroyDatabase(db);
    }
    return dpi / 96.f;
}

// Among the configs that fit, takes an opaque 24-bit visual: a 32-bit one makes compositors blend
// the window with the desktop wherever the frame's alpha is below 1.
static int choose_window_config(int samples, EGLConfig *config, XVisualInfo *visual) {
    EGLint want[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
        EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_DEPTH_SIZE, 24, EGL_STENCIL_SIZE, 8,
        EGL_SAMPLE_BUFFERS, samples > 1, EGL_SAMPLES, samples > 1 ? samples : 0, EGL_NONE};
    EGLConfig configs[128];
    EGLint count = 0;
    if (!eglChooseConfig(g.egl, want, configs, 128, &count)) return 0;
    int best = 0;
    for (EGLint i = 0; i < count; i++) {
        EGLint id = 0;
        eglGetConfigAttrib(g.egl, configs[i], EGL_NATIVE_VISUAL_ID, &id);
        XVisualInfo match = {.visualid = (VisualID)id};
        int found = 0;
        XVisualInfo *info = id ? XGetVisualInfo(g.x11, VisualIDMask, &match, &found) : NULL;
        if (info && found) {
            int score = info->depth == 24 ? 2 : 1;
            if (score > best) { best = score; *config = configs[i]; *visual = *info; }
        }
        if (info) XFree(info);
    }
    return best;
}

int32_t rf_init_window(const char *title, size_t title_len, uint32_t width, uint32_t height,
                       uint32_t samples, uint32_t allow_software) {
    if (g.open) return fail(ERR_ARGUMENT, "a context is already open on this thread");
    if (!width || !height || width > 16384 || height > 16384)
        return fail(ERR_ARGUMENT, "bad size %ux%u", width, height);
    if (samples > 64) return fail(ERR_ARGUMENT, "bad sample count %u", samples);
    g.x11 = XOpenDisplay(NULL);
    if (!g.x11) {
        const char *name = getenv("DISPLAY");
        return fail(ERR_DISPLAY, "can't open X11 display '%s'", name ? name : "");
    }
    g.egl = eglGetPlatformDisplay(EGL_PLATFORM_X11_KHR, g.x11, NULL);
    g.owns_display = 1;
    if (g.egl == EGL_NO_DISPLAY || !eglInitialize(g.egl, NULL, NULL)) {
        fail(ERR_DISPLAY, "no EGL on this X11 display (0x%x)", eglGetError());
        goto bad;
    }
    eglBindAPI(EGL_OPENGL_ES_API);
    EGLConfig config;
    XVisualInfo visual;
    if (!choose_window_config((int)samples, &config, &visual)) {
        fail(ERR_CONTEXT, "no OpenGL ES 3 window config with %u samples", samples);
        goto bad;
    }
    Window root = RootWindow(g.x11, visual.screen);
    g.colormap = XCreateColormap(g.x11, root, visual.visual, AllocNone);
    XSetWindowAttributes attributes = {
        .colormap = g.colormap,
        .event_mask = KeyPressMask | KeyReleaseMask | ButtonPressMask | ButtonReleaseMask |
                      PointerMotionMask | StructureNotifyMask | FocusChangeMask,
    };
    g.window = XCreateWindow(g.x11, root, 0, 0, width, height, 0, visual.depth, InputOutput,
                             visual.visual, CWColormap | CWEventMask | CWBorderPixel, &attributes);
    g.wm_delete = XInternAtom(g.x11, "WM_DELETE_WINDOW", False);
    XSetWMProtocols(g.x11, g.window, &g.wm_delete, 1);
    g.atom_clipboard = XInternAtom(g.x11, "CLIPBOARD", False);
    g.atom_utf8 = XInternAtom(g.x11, "UTF8_STRING", False);
    g.atom_targets = XInternAtom(g.x11, "TARGETS", False);
    g.atom_incr = XInternAtom(g.x11, "INCR", False);
    g.atom_pasted = XInternAtom(g.x11, "ROADFOLK_CLIPBOARD", False);
    // _NET_WM_NAME carries UTF-8; WM_NAME is the fallback older window managers read.
    XChangeProperty(g.x11, g.window, XInternAtom(g.x11, "_NET_WM_NAME", False),
                    g.atom_utf8, 8, PropModeReplace,
                    (const unsigned char *)title, (int)title_len);
    XChangeProperty(g.x11, g.window, XA_WM_NAME, XA_STRING, 8, PropModeReplace,
                    (const unsigned char *)title, (int)title_len);
    // A held key then repeats as presses only, without a release before each one.
    XkbSetDetectableAutoRepeat(g.x11, True, NULL);
    setlocale(LC_CTYPE, "");
    if (!XSetLocaleModifiers("")) XSetLocaleModifiers("@im=none");
    g.xim = XOpenIM(g.x11, NULL, NULL, NULL);
    if (!g.xim && XSetLocaleModifiers("@im=none")) g.xim = XOpenIM(g.x11, NULL, NULL, NULL);
    if (g.xim) {
        g.xic = XCreateIC(g.xim, XNInputStyle, XIMPreeditNothing | XIMStatusNothing,
                          XNClientWindow, g.window, XNFocusWindow, g.window, NULL);
    }
    XMapWindow(g.x11, g.window);
    XSync(g.x11, False);

    g.surface = eglCreatePlatformWindowSurface(g.egl, config, &g.window, NULL);
    g.context = create_context(g.egl, config);
    if (!g.surface || !g.context || !eglMakeCurrent(g.egl, g.surface, g.surface, g.context)) {
        fail(ERR_CONTEXT, "no OpenGL ES 3 window context (0x%x)", eglGetError());
        goto bad;
    }
    const char *renderer = (const char *)glGetString(GL_RENDERER);
    g.software = is_software(renderer);
    if (g.software && !allow_software) {
        fail(ERR_SOFTWARE, "software renderer refused: %s", renderer ? renderer : "?");
        goto bad;
    }
    // A window manager may already have picked another size.
    XWindowAttributes actual;
    XGetWindowAttributes(g.x11, g.window, &actual);
    g.width = g.screen.width = actual.width;
    g.height = g.screen.height = actual.height;
    g.screen.samples = samples > 1 ? (int)samples : 1;
    g.dpi = system_dpi(g.x11);
    setup_gl();
    glViewport(0, 0, g.width, g.height);
    return 1;
bad:
    rf_close();
    return 0;
}

size_t rf_info_text(uint32_t which, char *out, size_t cap) {
    if (!g.open) return 0;
    GLenum name = which == 0 ? GL_VENDOR : which == 1 ? GL_RENDERER : GL_VERSION;
    return copy_text((const char *)glGetString(name), out, cap);
}

uint32_t rf_is_software(void) { return (uint32_t)g.software; }
uint32_t rf_max_samples(void) { return (uint32_t)g.max_samples; }
int32_t rf_max_texture_size(void) { return g.max_texture; }
int32_t rf_max_fragment_uniform_vectors(void) { return g.max_fragment_uniforms; }
uint32_t rf_width(void) { return (uint32_t)g.width; }
uint32_t rf_height(void) { return (uint32_t)g.height; }
float rf_dpi_scale(void) { return g.dpi; }

uint64_t rf_now_ns(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000000u + (uint64_t)t.tv_nsec;
}

int32_t rf_swap_buffers(void) {
    if (!g.open) return fail(ERR_ARGUMENT, "no context is open on this thread");
    if (!g.surface) { glFlush(); return 1; }
    return eglSwapBuffers(g.egl, g.surface) ? 1 : fail(ERR_CONTEXT, "eglSwapBuffers failed (0x%x)", eglGetError());
}

void rf_set_vsync(uint32_t on) {
    if (g.surface) eglSwapInterval(g.egl, on ? 1 : 0);
}

void rf_finish(void) { if (g.open) glFinish(); }

// ---------------------------------------------------------------- Events

static void push_event(uint32_t kind, uint32_t code, float x, float y) {
    if (g.event_len == EVENT_CAPACITY) return;
    g.events[(g.event_head + g.event_len++) % EVENT_CAPACITY] = (RfEvent){kind, code, x, y};
}

// Key codes match `Key` in event.blood: ASCII for printable keys, the rest from 256 up.
static uint32_t key_code(KeySym s) {
    if (s >= XK_a && s <= XK_z) return (uint32_t)(s - XK_a) + 'A';
    if (s >= XK_A && s <= XK_Z) return (uint32_t)(s - XK_A) + 'A';
    if (s >= XK_0 && s <= XK_9) return (uint32_t)(s - XK_0) + '0';
    if (s >= XK_F1 && s <= XK_F12) return (uint32_t)(s - XK_F1) + 290;
    if (s >= XK_KP_0 && s <= XK_KP_9) return (uint32_t)(s - XK_KP_0) + 320;
    switch (s) {
    case XK_space: return ' ';
    case XK_minus: return '-';
    case XK_plus: case XK_equal: return '=';
    case XK_comma: return ',';
    case XK_period: return '.';
    case XK_slash: return '/';
    case XK_Escape: return 256;
    case XK_Return: return 257;
    case XK_Tab: case XK_ISO_Left_Tab: return 258;
    case XK_BackSpace: return 259;
    case XK_Insert: return 260;
    case XK_Delete: return 261;
    case XK_Right: return 262;
    case XK_Left: return 263;
    case XK_Down: return 264;
    case XK_Up: return 265;
    case XK_Page_Up: return 266;
    case XK_Page_Down: return 267;
    case XK_Home: return 268;
    case XK_End: return 269;
    // Without NumLock the keypad reports navigation keys, but it is still the same key.
    case XK_KP_Insert: return 320;
    case XK_KP_End: return 321;
    case XK_KP_Down: return 322;
    case XK_KP_Page_Down: return 323;
    case XK_KP_Left: return 324;
    case XK_KP_Begin: return 325;
    case XK_KP_Right: return 326;
    case XK_KP_Home: return 327;
    case XK_KP_Up: return 328;
    case XK_KP_Page_Up: return 329;
    case XK_KP_Decimal: case XK_KP_Separator: case XK_KP_Delete: return 330;
    case XK_KP_Divide: return 331;
    case XK_KP_Multiply: return 332;
    case XK_KP_Subtract: return 333;
    case XK_KP_Add: return 334;
    case XK_KP_Enter: return 335;
    case XK_Shift_L: return 340;
    case XK_Control_L: return 341;
    case XK_Alt_L: case XK_Meta_L: return 342;
    case XK_Shift_R: return 344;
    case XK_Control_R: return 345;
    case XK_Alt_R: case XK_Meta_R: case XK_ISO_Level3_Shift: return 346;
    default: return 0;
    }
}

static void release_keys(void) {
    for (uint32_t code = 0; code < 512; code++) {
        if (g.pressed[code / 32] >> (code % 32) & 1) push_event(EV_KEY_UP, code, 0.f, 0.f);
    }
    memset(g.pressed, 0, sizeof g.pressed);
}

static uint32_t keysym_to_utf32(KeySym sym) {
    typedef uint32_t (*XkbToUtf32)(uint32_t);
    static int probed = 0;
    static XkbToUtf32 xkb_fn = NULL;
    if (!probed) {
        probed = 1;
        void *lib = dlopen("libxkbcommon.so.0", RTLD_LAZY);
        if (lib) xkb_fn = (XkbToUtf32)(void (*)(void))dlsym(lib, "xkb_keysym_to_utf32");
    }
    uint32_t cp = 0;
    if (xkb_fn) {
        cp = xkb_fn((uint32_t)sym);
    } else if ((sym >= 0x0020 && sym <= 0x007E) || (sym >= 0x00A0 && sym <= 0x00FF)) {
        cp = (uint32_t)sym;
    } else if (sym >= 0x01000100 && sym <= 0x0110FFFF) {
        cp = (uint32_t)(sym - 0x01000000);
    }
    if (cp > 0x10FFFF || (cp >= 0xD800 && cp <= 0xDFFF)) return 0;
    return cp;
}

static void push_utf8_chars(const char *text, int n) {
    for (int i = 0; i < n; ) {
        uint8_t b0 = (uint8_t)text[i];
        uint32_t cp = 0;
        int len = 1;
        if (b0 < 0x80) {
            cp = b0;
        } else if ((b0 & 0xE0) == 0xC0 && i + 1 < n) {
            uint8_t b1 = (uint8_t)text[i + 1];
            if ((b1 & 0xC0) == 0x80) { cp = ((uint32_t)(b0 & 0x1F) << 6) | (b1 & 0x3F); len = 2; }
            if (cp < 0x80) cp = 0;
        } else if ((b0 & 0xF0) == 0xE0 && i + 2 < n) {
            uint8_t b1 = (uint8_t)text[i + 1], b2 = (uint8_t)text[i + 2];
            if ((b1 & 0xC0) == 0x80 && (b2 & 0xC0) == 0x80) {
                cp = ((uint32_t)(b0 & 0x0F) << 12) | ((uint32_t)(b1 & 0x3F) << 6) | (b2 & 0x3F);
                len = 3;
            }
            if (cp < 0x800 || (cp >= 0xD800 && cp <= 0xDFFF)) cp = 0;
        } else if ((b0 & 0xF8) == 0xF0 && i + 3 < n) {
            uint8_t b1 = (uint8_t)text[i + 1], b2 = (uint8_t)text[i + 2], b3 = (uint8_t)text[i + 3];
            if ((b1 & 0xC0) == 0x80 && (b2 & 0xC0) == 0x80 && (b3 & 0xC0) == 0x80) {
                cp = ((uint32_t)(b0 & 0x07) << 18) | ((uint32_t)(b1 & 0x3F) << 12) |
                     ((uint32_t)(b2 & 0x3F) << 6) | (b3 & 0x3F);
                len = 4;
            }
            if (cp < 0x10000 || cp > 0x10FFFF) cp = 0;
        }
        if (cp) push_event(EV_CHAR, cp, 0.f, 0.f);
        i += len;
    }
}

static void on_key(XKeyEvent *e, int down) {
    // Level 0 ignores Shift, so "+" and "=" are the same key. Layouts that put digits on level 1
    // (AZERTY) fall back to it.
    uint32_t code = key_code(XkbKeycodeToKeysym(g.x11, (KeyCode)e->keycode, 0, 0));
    if (!code) code = key_code(XkbKeycodeToKeysym(g.x11, (KeyCode)e->keycode, 0, 1));
    if (code) {
        uint32_t *word = &g.pressed[code / 32], bit = 1u << (code % 32);
        if (down) push_event(EV_KEY_DOWN, code, *word & bit ? 1.f : 0.f, 0.f);
        else push_event(EV_KEY_UP, code, 0.f, 0.f);
        *word = down ? *word | bit : *word & ~bit;
    }
    if (down) {
        char text[32];
        KeySym sym = NoSymbol;
        int n = 0;
        if (g.xic) {
            Status status = 0;
            n = Xutf8LookupString(g.xic, e, text, (int)sizeof text, &sym, &status);
            if ((status == XLookupChars || status == XLookupBoth) && n > 0) {
                push_utf8_chars(text, n);
                return;
            }
        } else {
            n = XLookupString(e, text, sizeof text, &sym, NULL);
            if (n > 0) {
                for (int i = 0; i < n; i++) push_event(EV_CHAR, (unsigned char)text[i], 0.f, 0.f);
                return;
            }
        }
        if (sym != NoSymbol && !(e->state & (ControlMask | Mod1Mask))) {
            uint32_t cp = keysym_to_utf32(sym);
            if (cp) push_event(EV_CHAR, cp, 0.f, 0.f);
        }
    }
}

static void on_button(XButtonEvent *e, int down) {
    float x = (float)e->x, y = (float)e->y;
    switch (e->button) {
    case Button1: push_event(down ? EV_MOUSE_DOWN : EV_MOUSE_UP, 0, x, y); break;
    case Button3: push_event(down ? EV_MOUSE_DOWN : EV_MOUSE_UP, 1, x, y); break;
    case Button2: push_event(down ? EV_MOUSE_DOWN : EV_MOUSE_UP, 2, x, y); break;
    // X11 sends each wheel notch as a click of buttons 4 to 7.
    case Button4: if (down) push_event(EV_WHEEL, 0, 0.f, 1.f); break;
    case Button5: if (down) push_event(EV_WHEEL, 0, 0.f, -1.f); break;
    case 6: if (down) push_event(EV_WHEEL, 0, -1.f, 0.f); break;
    case 7: if (down) push_event(EV_WHEEL, 0, 1.f, 0.f); break;
    }
}

// The program that asked may be gone by now, and Xlib's own handler would end ours for it.
static int ignore_x11_error(Display *x11, XErrorEvent *e) { (void)x11; (void)e; return 0; }

// Encodes UTF-8 into ISO-8859-1. Returns 0 if any code point is above U+00FF or invalid UTF-8.
// When `out` is NULL, only checks whether the text fits in Latin-1 and writes the byte count.
static int utf8_to_latin1(const char *src, size_t len, unsigned char *out, size_t *out_len) {
    size_t n = 0;
    for (size_t i = 0; i < len; ) {
        uint8_t b0 = (uint8_t)src[i];
        uint32_t cp;
        if (b0 < 0x80) {
            cp = b0;
            i += 1;
        } else if ((b0 == 0xC2 || b0 == 0xC3) && i + 1 < len) {
            uint8_t b1 = (uint8_t)src[i + 1];
            if ((b1 & 0xC0) != 0x80) return 0;
            cp = ((uint32_t)(b0 & 0x1F) << 6) | (uint32_t)(b1 & 0x3F);
            i += 2;
        } else {
            return 0;
        }
        if (out) out[n] = (unsigned char)cp;
        n++;
    }
    if (out_len) *out_len = n;
    return 1;
}

// Hands the copied text to a program that wants to paste it, or tells it that there is none.
static void on_selection_request(const XSelectionRequestEvent *ask) {
    // Older programs name no property and expect the answer under the target's name.
    Atom property = ask->property ? ask->property : ask->target;
    XEvent answer = {.xselection = {
        .type = SelectionNotify, .requestor = ask->requestor, .selection = ask->selection,
        .target = ask->target, .property = None, .time = ask->time,
    }};
    XSync(g.x11, False); // Errors of earlier requests still belong to the usual handler.
    XErrorHandler usual = XSetErrorHandler(ignore_x11_error);
    // One request has to hold all of it: longer texts would need the INCR protocol.
    int fits = g.clipboard && g.clipboard_len + 64 <= 4 * (size_t)XMaxRequestSize(g.x11);
    if (ask->selection == g.atom_clipboard && fits) {
        size_t latin1_len = 0;
        int has_latin1 = utf8_to_latin1(g.clipboard, g.clipboard_len, NULL, &latin1_len);
        if (ask->target == g.atom_targets) {
            const Atom targets[] = {g.atom_targets, g.atom_utf8, XA_STRING};
            XChangeProperty(g.x11, ask->requestor, property, XA_ATOM, 32, PropModeReplace,
                            (const unsigned char *)targets, has_latin1 ? 3 : 2);
            answer.xselection.property = property;
        } else if (ask->target == g.atom_utf8) {
            XChangeProperty(g.x11, ask->requestor, property, ask->target, 8, PropModeReplace,
                            (const unsigned char *)g.clipboard, (int)g.clipboard_len);
            answer.xselection.property = property;
        } else if (ask->target == XA_STRING && has_latin1) {
            unsigned char *buf = latin1_len ? malloc(latin1_len) : NULL;
            if (!latin1_len || buf) {
                utf8_to_latin1(g.clipboard, g.clipboard_len, buf, NULL);
                XChangeProperty(g.x11, ask->requestor, property, XA_STRING, 8, PropModeReplace,
                                buf ? buf : (const unsigned char *)"", (int)latin1_len);
                free(buf);
                answer.xselection.property = property;
            }
        }
    }
    XSendEvent(g.x11, ask->requestor, False, NoEventMask, &answer);
    XSync(g.x11, False);
    XSetErrorHandler(usual);
}

static void pump_x11(void) {
    // One X event makes at most 128 of ours (every held key released), so nothing is dropped.
    while (g.event_len + 128 <= EVENT_CAPACITY && XPending(g.x11)) {
        XEvent e;
        XNextEvent(g.x11, &e);
        switch (e.type) {
        case KeyPress: on_key(&e.xkey, 1); break;
        case KeyRelease: on_key(&e.xkey, 0); break;
        case ButtonPress: on_button(&e.xbutton, 1); break;
        case ButtonRelease: on_button(&e.xbutton, 0); break;
        case MotionNotify: push_event(EV_MOUSE_MOVE, 0, (float)e.xmotion.x, (float)e.xmotion.y); break;
        case ConfigureNotify:
            if (e.xconfigure.width != g.width || e.xconfigure.height != g.height) {
                g.width = g.screen.width = e.xconfigure.width;
                g.height = g.screen.height = e.xconfigure.height;
                push_event(EV_RESIZE, 0, (float)g.width, (float)g.height);
            }
            break;
        case FocusIn: push_event(EV_FOCUS, 1, 0.f, 0.f); break;
        case FocusOut:
            // The releases go to another window, so end every held key here.
            release_keys();
            push_event(EV_FOCUS, 0, 0.f, 0.f);
            break;
        case ClientMessage:
            if ((Atom)e.xclient.data.l[0] == g.wm_delete) push_event(EV_CLOSE, 0, 0.f, 0.f);
            break;
        case SelectionRequest: on_selection_request(&e.xselectionrequest); break;
        case MappingNotify: XRefreshKeyboardMapping(&e.xmapping); break;
        }
    }
}

// Fills `out` and returns how many were written. Call until it returns less than `cap`.
size_t rf_poll_events(RfEvent *out, size_t cap) {
    if (g.x11) pump_x11();
    size_t n = 0;
    while (n < cap && g.event_len) {
        out[n++] = g.events[g.event_head];
        g.event_head = (g.event_head + 1) % EVENT_CAPACITY;
        g.event_len--;
    }
    return n;
}

// ---------------------------------------------------------------- Clipboard

enum { CLIPBOARD_WAIT_MS = 250 };

// Offers UTF-8 text to other programs until one of them copies something, or the window closes.
void rf_clipboard_set(const char *text, size_t len) {
    if (!g.window) return;
    char *kept = malloc(len + 1);
    if (!kept) return;
    if (len) memcpy(kept, text, len);
    free(g.clipboard);
    g.clipboard = kept;
    g.clipboard_len = len;
    XSetSelectionOwner(g.x11, g.atom_clipboard, g.window, CurrentTime);
    XFlush(g.x11);
}

// Takes the answer to XConvertSelection out of the queue and leaves all other events in it.
// False if none has come by `deadline`.
static int await_selection(XEvent *e, uint64_t deadline) {
    while (!XCheckTypedWindowEvent(g.x11, g.window, SelectionNotify, e)) {
        if (rf_now_ns() >= deadline) return 0;
        struct pollfd fd = {.fd = ConnectionNumber(g.x11), .events = POLLIN};
        poll(&fd, 1, 5);
    }
    return 1;
}

// Copies the clipboard's text into `out` as UTF-8, no more than `cap` bytes of it, and returns how
// many. -1 without a window, without text, or if the program that has it doesn't answer in time.
int32_t rf_clipboard_get(char *out, size_t cap) {
    if (!g.window || !cap) return -1;
    if (cap > INT32_MAX) cap = INT32_MAX;
    Window owner = XGetSelectionOwner(g.x11, g.atom_clipboard);
    if (owner == None) return -1;
    if (owner == g.window) {
        size_t n = g.clipboard_len < cap ? g.clipboard_len : cap;
        if (n) memcpy(out, g.clipboard, n);
        return n ? (int32_t)n : -1;
    }
    uint64_t deadline = rf_now_ns() + CLIPBOARD_WAIT_MS * (uint64_t)1000000;
    const Atom targets[] = {g.atom_utf8, XA_STRING};
    for (int i = 0; i < 2; i++) {
        XEvent e;
        // An answer that came too late for the last call isn't one to this.
        while (XCheckTypedWindowEvent(g.x11, g.window, SelectionNotify, &e)) {}
        XDeleteProperty(g.x11, g.window, g.atom_pasted);
        XConvertSelection(g.x11, g.atom_clipboard, targets[i], g.atom_pasted, g.window, CurrentTime);
        if (!await_selection(&e, deadline)) return -1;
        if (e.xselection.property == None) continue; // Not in this format.
        Atom type = None;
        int format = 0;
        unsigned long count = 0, left = 0;
        unsigned char *data = NULL;
        int read = XGetWindowProperty(g.x11, g.window, g.atom_pasted, 0, (long)((cap + 3) / 4), False,
                                      AnyPropertyType, &type, &format, &count, &left, &data);
        XDeleteProperty(g.x11, g.window, g.atom_pasted);
        size_t n = 0;
        // INCR announces a text too long for one piece, which is none for a text field.
        if (read == Success && data && format == 8 && type != g.atom_incr) {
            for (size_t k = 0; k < count; k++) {
                uint8_t c = data[k];
                // STRING is Latin-1.
                int wide = targets[i] == XA_STRING && c >= 0x80;
                if (n + 1 + (size_t)wide > cap) break;
                if (wide) out[n++] = (char)(0xC0 | c >> 6);
                out[n++] = (char)(wide ? 0x80 | (c & 0x3F) : c);
            }
        }
        if (data) XFree(data);
        return n ? (int32_t)n : -1;
    }
    return -1;
}

// ---------------------------------------------------------------- Shaders

static GLuint compile(GLenum kind, const char *source, size_t len) {
    GLuint shader = glCreateShader(kind);
    const char *parts[2] = {"", source};
    GLint lengths[2] = {0, (GLint)len};
    // Without a version line this is GLSL ES 1.00, like the rest of Roadfolk's shaders.
    if (!memmem(source, len, "#version", 8)) { parts[0] = "#version 100\n"; lengths[0] = 13; }
    glShaderSource(shader, 2, parts, lengths);
    glCompileShader(shader);
    GLint ok = 0;
    glGetShaderiv(shader, GL_COMPILE_STATUS, &ok);
    if (ok) return shader;
    char log[4096] = "";
    glGetShaderInfoLog(shader, sizeof log, NULL, log);
    glDeleteShader(shader);
    fail(ERR_SHADER, "%s shader: %s", kind == GL_VERTEX_SHADER ? "vertex" : kind == GL_COMPUTE_SHADER ? "compute" : "fragment", log);
    return 0;
}

uint32_t rf_shader_create(const char *vertex, size_t vertex_len, const char *fragment, size_t fragment_len) {
    if (!g.open) { fail(ERR_ARGUMENT, "no context is open on this thread"); return 0; }
    GLuint v = compile(GL_VERTEX_SHADER, vertex, vertex_len);
    if (!v) return 0;
    GLuint f = compile(GL_FRAGMENT_SHADER, fragment, fragment_len);
    if (!f) { glDeleteShader(v); return 0; }
    GLuint program = glCreateProgram();
    glAttachShader(program, v);
    glAttachShader(program, f);
    // One attribute layout for every shader, so buffers and shaders mix freely.
    static const char *const names[] = {"position", "texcoord", "color0", "normal", "extra"};
    for (GLuint i = 0; i < 5; i++) glBindAttribLocation(program, i, names[i]);
    glLinkProgram(program);
    glDeleteShader(v);
    glDeleteShader(f);
    GLint ok = 0;
    glGetProgramiv(program, GL_LINK_STATUS, &ok);
    if (ok) return program;
    char log[4096] = "";
    glGetProgramInfoLog(program, sizeof log, NULL, log);
    glDeleteProgram(program);
    fail(ERR_SHADER, "link: %s", log);
    return 0;
}

void rf_shader_use(uint32_t program) {
    if (!g.open) return;
    g.program = program;
    glUseProgram(program);
}

void rf_shader_destroy(uint32_t program) {
    if (!g.open) return;
    if (g.program == program) rf_shader_use(0);
    glDeleteProgram(program);
}

int32_t rf_uniform_location(uint32_t program, const char *name, size_t len) {
    char text[256];
    if (!g.open || len >= sizeof text) return -1;
    memcpy(text, name, len);
    text[len] = 0;
    return glGetUniformLocation(program, text);
}

void rf_uniform_i32(int32_t at, int32_t v) { if (g.open) glUniform1i(at, v); }

// `components` is 1 to 4 for floats and vectors, or 16 for column-major mat4s; `len` counts floats.
void rf_uniform_floats(int32_t at, uint32_t components, const float *v, size_t len) {
    if (!g.open) return;
    GLsizei n = (GLsizei)(len / components);
    switch (components) {
    case 1: glUniform1fv(at, n, v); break;
    case 2: glUniform2fv(at, n, v); break;
    case 3: glUniform3fv(at, n, v); break;
    case 4: glUniform4fv(at, n, v); break;
    case 16: glUniformMatrix4fv(at, n, GL_FALSE, v); break;
    }
}

// ---------------------------------------------------------------- Buffers and drawing

// Returns the new layout's index, or -1.
int32_t rf_layout_create(uint32_t stride, const RfAttribute *attributes, size_t count) {
    if (!g.open) { fail(ERR_ARGUMENT, "no context is open on this thread"); return -1; }
    if (g.layout_count == MAX_LAYOUTS) { fail(ERR_ARGUMENT, "more than %d vertex layouts", MAX_LAYOUTS); return -1; }
    if (!count || count > MAX_ATTRIBUTES || !stride || stride > 2048) {
        fail(ERR_ARGUMENT, "a layout needs 1 to %d attributes and a stride of 1 to 2048", MAX_ATTRIBUTES);
        return -1;
    }
    for (size_t i = 0; i < count; i++) {
        RfAttribute a = attributes[i];
        uint32_t size = a.components * (a.format == FORMAT_F32 ? 4 : 1);
        if (a.location >= 16 || !a.components || a.components > 4 || a.format > FORMAT_UNORM8 || a.offset > stride || a.offset + size > stride) {
            fail(ERR_ARGUMENT, "vertex attribute %zu doesn't fit its layout", i);
            return -1;
        }
    }
    return (int32_t)add_layout(stride, attributes, count);
}

uint32_t rf_layout_stride(uint32_t layout) { return layout < g.layout_count ? g.layouts[layout].stride : 0; }

// `count` is in vertices, or in floats when `stride` is 4 (custom layouts).
uint32_t rf_vertices_create(uint32_t layout, uint32_t stride, const void *data, size_t count, uint32_t dynamic) {
    if (!g.open || layout >= g.layout_count) { fail(ERR_ARGUMENT, "unknown vertex layout %u", layout); return 0; }
    VertexBuffer b = {.layout = layout, .dynamic = dynamic, .bytes = count * stride};
    drain_gl();
    glGenBuffers(1, &b.vbo);
    glGenVertexArrays(1, &b.vao);
    glBindVertexArray(b.vao);
    glBindBuffer(GL_ARRAY_BUFFER, b.vbo);
    glBufferData(GL_ARRAY_BUFFER, (GLsizeiptr)b.bytes, count ? data : NULL, dynamic ? GL_DYNAMIC_DRAW : GL_STATIC_DRAW);
    const Layout *l = &g.layouts[layout];
    for (uint32_t i = 0; i < l->count; i++) glEnableVertexAttribArray(l->attributes[i].location);
    point_attributes(l, 0);
    glBindVertexArray(0);
    uint32_t handle = gl_ok("vertex buffer") ? table_add(&g.vertex_buffers, sizeof b, &b) : 0;
    if (!handle) { glDeleteBuffers(1, &b.vbo); glDeleteVertexArrays(1, &b.vao); }
    return handle;
}

// Replacing from 0 may grow the buffer and never waits for the GPU to finish reading the old data.
int32_t rf_vertices_update(uint32_t handle, uint32_t stride, size_t first, const void *data, size_t count) {
    VertexBuffer *b = VERTICES(handle);
    if (!b) return fail(ERR_ARGUMENT, "unknown vertex buffer");
    if (!stride || first > SIZE_MAX / stride || count > SIZE_MAX / stride)
        return fail(ERR_ARGUMENT, "invalid vertex update range");
    size_t offset = first * stride, bytes = count * stride;
    // Only a full replacement may grow the buffer.
    if (first && (bytes > b->bytes || offset > b->bytes - bytes))
        return fail(ERR_ARGUMENT, "vertex update past the end of its buffer");
    glBindBuffer(GL_ARRAY_BUFFER, b->vbo);
    if (offset == 0 && bytes >= b->bytes) {
        drain_gl();
        glBufferData(GL_ARRAY_BUFFER, (GLsizeiptr)bytes, count ? data : NULL, b->dynamic ? GL_DYNAMIC_DRAW : GL_STATIC_DRAW);
        if (!gl_ok("vertex buffer")) return 0;
        b->bytes = bytes;
        return 1;
    }
    if (bytes) glBufferSubData(GL_ARRAY_BUFFER, (GLintptr)offset, (GLsizeiptr)bytes, data);
    return 1;
}

void rf_vertices_destroy(uint32_t handle) {
    VertexBuffer *b = VERTICES(handle);
    if (!b) return;
    glDeleteBuffers(1, &b->vbo);
    glDeleteVertexArrays(1, &b->vao);
    memset(b, 0, sizeof *b);
}

uint32_t rf_indices_create(const void *data, size_t count, uint32_t wide, uint32_t dynamic) {
    if (!g.open) { fail(ERR_ARGUMENT, "no context is open on this thread"); return 0; }
    IndexBuffer b = {.wide = wide, .dynamic = dynamic, .count = count};
    drain_gl();
    // The element binding belongs to the bound VAO; none is bound outside a draw.
    glGenBuffers(1, &b.ibo);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, b.ibo);
    glBufferData(GL_ELEMENT_ARRAY_BUFFER, (GLsizeiptr)(count * (wide ? 4 : 2)), count ? data : NULL, dynamic ? GL_DYNAMIC_DRAW : GL_STATIC_DRAW);
    uint32_t handle = gl_ok("index buffer") ? table_add(&g.index_buffers, sizeof b, &b) : 0;
    if (!handle) glDeleteBuffers(1, &b.ibo);
    return handle;
}

int32_t rf_indices_update(uint32_t handle, const void *data, size_t count, uint32_t wide) {
    IndexBuffer *b = INDICES(handle);
    if (!b) return fail(ERR_ARGUMENT, "unknown index buffer");
    if (b->wide != wide) return fail(ERR_ARGUMENT, "the index buffer holds %s indices", b->wide ? "u32" : "u16");
    drain_gl();
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, b->ibo);
    glBufferData(GL_ELEMENT_ARRAY_BUFFER, (GLsizeiptr)(count * (wide ? 4 : 2)), count ? data : NULL, b->dynamic ? GL_DYNAMIC_DRAW : GL_STATIC_DRAW);
    if (!gl_ok("index buffer")) return 0;
    b->count = count;
    return 1;
}

void rf_indices_destroy(uint32_t handle) {
    IndexBuffer *b = INDICES(handle);
    if (!b) return;
    glDeleteBuffers(1, &b->ibo);
    memset(b, 0, sizeof *b);
}

static const GLenum primitives[] = {GL_TRIANGLES, GL_TRIANGLE_STRIP, GL_LINES, GL_LINE_STRIP, GL_POINTS};

static void count_draw(uint32_t primitive, size_t count) {
    g.draw_calls++;
    if (primitive == 0) g.triangles += count / 3;
    if (primitive == 1 && count > 2) g.triangles += count - 2;
}

int32_t rf_draw_indexed(uint32_t vertices, uint32_t indices, uint32_t offset, uint32_t count, uint32_t primitive) {
    VertexBuffer *v = VERTICES(vertices);
    IndexBuffer *i = INDICES(indices);
    if (!v || !i || primitive > 4) return fail(ERR_ARGUMENT, "unknown vertex or index buffer");
    if (offset > i->count || count > i->count - offset) return fail(ERR_ARGUMENT, "index range past the end of its buffer");
    if (!g.program) return fail(ERR_ARGUMENT, "no shader is in use");
    if (!count) return 1;
    glBindVertexArray(v->vao);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, i->ibo);
    glDrawElements(primitives[primitive], (GLsizei)count, i->wide ? GL_UNSIGNED_INT : GL_UNSIGNED_SHORT,
                   (const void *)(uintptr_t)(offset * (i->wide ? 4u : 2u)));
    glBindVertexArray(0);
    count_draw(primitive, count);
    return 1;
}

// Copies into the ring and returns the byte offset of the copy, or -1. The ring must be bound.
static int64_t ring_write(Ring *r, GLenum kind, const void *data, size_t bytes) {
    size_t at = (r->at + 3) & ~(size_t)3;
    if (at + bytes > r->size) {
        size_t size = r->size;
        while (size < bytes) size *= 2;
        ring_resize(r, kind, size);
        at = 0;
    }
    // Unsynchronized is safe: a range is written once, and a full ring gets fresh storage.
    void *to = glMapBufferRange(kind, (GLintptr)at, (GLsizeiptr)bytes,
                                GL_MAP_WRITE_BIT | GL_MAP_INVALIDATE_RANGE_BIT | GL_MAP_UNSYNCHRONIZED_BIT);
    if (!to) return -1;
    memcpy(to, data, bytes);
    glUnmapBuffer(kind);
    r->at = at + bytes;
    return (int64_t)at;
}

int32_t rf_draw_immediate(uint32_t layout, uint32_t stride, const void *vertices, size_t vertex_count,
                          const uint16_t *indices, size_t index_count, uint32_t primitive) {
    if (!g.open || layout >= g.layout_count || primitive > 4) return fail(ERR_ARGUMENT, "unknown vertex layout %u", layout);
    if (!g.program) return fail(ERR_ARGUMENT, "no shader is in use");
    if (!vertex_count || !index_count) return 1;
    const Layout *l = &g.layouts[layout];
    glBindVertexArray(l->stream_vao);
    glBindBuffer(GL_ARRAY_BUFFER, g.vertices.name);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, g.indices.name);
    int64_t v = ring_write(&g.vertices, GL_ARRAY_BUFFER, vertices, vertex_count * stride);
    int64_t i = ring_write(&g.indices, GL_ELEMENT_ARRAY_BUFFER, indices, index_count * 2);
    if (v < 0 || i < 0) {
        glBindVertexArray(0);
        return fail(ERR_GL, "can't map the streaming buffers");
    }
    point_attributes(l, (size_t)v);
    glDrawElements(primitives[primitive], (GLsizei)index_count, GL_UNSIGNED_SHORT, (const void *)(uintptr_t)i);
    glBindVertexArray(0);
    count_draw(primitive, index_count);
    return 1;
}

// ---------------------------------------------------------------- Textures

static void set_filter(uint32_t filter, int mipmaps) {
    // 0 nearest, 1 linear, 2 smooth when shrunk but with hard pixels when enlarged.
    GLint min = filter == 0 ? (mipmaps ? GL_NEAREST_MIPMAP_NEAREST : GL_NEAREST)
                            : (mipmaps ? GL_LINEAR_MIPMAP_LINEAR : GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, min);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, filter == 1 ? GL_LINEAR : GL_NEAREST);
}

uint32_t rf_texture_create(uint32_t width, uint32_t height, const uint8_t *rgba, size_t len,
                           uint32_t filter, uint32_t mipmaps, uint32_t clamp) {
    if (!g.open) { fail(ERR_ARGUMENT, "no context is open on this thread"); return 0; }
    if (!width || !height || width > (uint32_t)g.max_texture || height > (uint32_t)g.max_texture) {
        fail(ERR_ARGUMENT, "bad texture size %ux%u (limit %d)", width, height, g.max_texture);
        return 0;
    }
    if (len != (size_t)width * height * 4) {
        fail(ERR_ARGUMENT, "a %ux%u texture needs %zu bytes, not %zu", width, height, (size_t)width * height * 4, len);
        return 0;
    }
    GLsizei levels = 1;
    if (mipmaps) for (uint32_t n = width > height ? width : height; n > 1; n >>= 1) levels++;
    GLuint texture;
    drain_gl();
    glGenTextures(1, &texture);
    glActiveTexture(SCRATCH_UNIT);
    glBindTexture(GL_TEXTURE_2D, texture);
    glTexStorage2D(GL_TEXTURE_2D, levels, GL_RGBA8, (GLsizei)width, (GLsizei)height);
    glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, (GLsizei)width, (GLsizei)height, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
    set_filter(filter, (int)mipmaps);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, clamp ? GL_CLAMP_TO_EDGE : GL_REPEAT);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, clamp ? GL_CLAMP_TO_EDGE : GL_REPEAT);
    if (mipmaps) glGenerateMipmap(GL_TEXTURE_2D);
    if (gl_ok("texture")) return texture;
    glDeleteTextures(1, &texture);
    return 0;
}

int32_t rf_texture_update(uint32_t texture, uint32_t x, uint32_t y, uint32_t width, uint32_t height,
                          const uint8_t *rgba, size_t len, uint32_t mipmaps) {
    if (!g.open || !texture) return fail(ERR_ARGUMENT, "unknown texture");
    if (len != (size_t)width * height * 4)
        return fail(ERR_ARGUMENT, "a %ux%u region needs %zu bytes, not %zu", width, height, (size_t)width * height * 4, len);
    if (!len) return 1;
    drain_gl();
    glActiveTexture(SCRATCH_UNIT);
    glBindTexture(GL_TEXTURE_2D, texture);
    glTexSubImage2D(GL_TEXTURE_2D, 0, (GLint)x, (GLint)y, (GLsizei)width, (GLsizei)height, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
    if (mipmaps) glGenerateMipmap(GL_TEXTURE_2D);
    return gl_ok("texture update");
}

void rf_texture_bind(uint32_t unit, uint32_t texture) {
    if (!g.open || unit >= TEXTURE_UNITS) return;
    glActiveTexture(GL_TEXTURE0 + unit);
    glBindTexture(GL_TEXTURE_2D, texture);
}

void rf_texture_destroy(uint32_t texture) {
    if (g.open && texture && texture != g.white) glDeleteTextures(1, &texture);
}

uint32_t rf_texture_white(void) { return g.white; }

// ---------------------------------------------------------------- Render targets

static void free_target(Target *t) {
    glDeleteFramebuffers(1, &t->draw_fbo);
    if (t->sample_fbo != t->draw_fbo) glDeleteFramebuffers(1, &t->sample_fbo);
    glDeleteTextures(1, &t->texture);
    glDeleteRenderbuffers(1, &t->color_rb);
    glDeleteRenderbuffers(1, &t->depth_rb);
    memset(t, 0, sizeof *t);
}

// Leaves the new framebuffer bound; callers rebind what they need.
static int make_target(Target *t, int width, int height, int with_depth, int samples, int linear) {
    if (samples > g.max_samples) samples = g.max_samples;
    if (samples < 1) samples = 1;
    *t = (Target){.width = width, .height = height, .samples = samples};
    drain_gl();
    glGenTextures(1, &t->texture);
    glActiveTexture(SCRATCH_UNIT);
    glBindTexture(GL_TEXTURE_2D, t->texture);
    glTexStorage2D(GL_TEXTURE_2D, 1, GL_RGBA8, width, height);
    set_filter(linear ? 1 : 0, 0);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glGenFramebuffers(1, &t->sample_fbo);
    glBindFramebuffer(GL_FRAMEBUFFER, t->sample_fbo);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, t->texture, 0);
    GLenum status = glCheckFramebufferStatus(GL_FRAMEBUFFER);
    t->draw_fbo = t->sample_fbo;
    if (samples > 1) {
        glGenFramebuffers(1, &t->draw_fbo);
        glBindFramebuffer(GL_FRAMEBUFFER, t->draw_fbo);
        glGenRenderbuffers(1, &t->color_rb);
        glBindRenderbuffer(GL_RENDERBUFFER, t->color_rb);
        glRenderbufferStorageMultisample(GL_RENDERBUFFER, samples, GL_RGBA8, width, height);
        glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, t->color_rb);
    }
    if (with_depth) {
        glGenRenderbuffers(1, &t->depth_rb);
        glBindRenderbuffer(GL_RENDERBUFFER, t->depth_rb);
        if (samples > 1) glRenderbufferStorageMultisample(GL_RENDERBUFFER, samples, GL_DEPTH24_STENCIL8, width, height);
        else glRenderbufferStorage(GL_RENDERBUFFER, GL_DEPTH24_STENCIL8, width, height);
        glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_STENCIL_ATTACHMENT, GL_RENDERBUFFER, t->depth_rb);
    }
    if (status == GL_FRAMEBUFFER_COMPLETE) status = glCheckFramebufferStatus(GL_FRAMEBUFFER);
    int ok = gl_ok("render target");
    if (ok && status != GL_FRAMEBUFFER_COMPLETE) ok = fail(ERR_GL, "incomplete render target (0x%x)", status);
    if (!ok) free_target(t);
    return ok;
}

static void rebind(void) {
    Target *t = target_of(g.bound);
    glBindFramebuffer(GL_FRAMEBUFFER, t ? t->draw_fbo : g.screen.draw_fbo);
}

uint32_t rf_target_create(uint32_t width, uint32_t height, uint32_t with_depth, uint32_t samples, uint32_t linear) {
    if (!g.open) { fail(ERR_ARGUMENT, "no context is open on this thread"); return 0; }
    if (!width || !height || width > (uint32_t)g.max_texture || height > (uint32_t)g.max_texture || samples > 64) {
        fail(ERR_ARGUMENT, "bad render target %ux%u with %u samples", width, height, samples);
        return 0;
    }
    Target t;
    int ok = make_target(&t, (int)width, (int)height, (int)with_depth, (int)samples, (int)linear);
    rebind();
    if (!ok) return 0;
    uint32_t handle = table_add(&g.targets, sizeof t, &t);
    if (!handle) free_target(&t);
    return handle;
}

uint32_t rf_target_texture(uint32_t handle) {
    Target *t = TARGET(handle);
    return t ? t->texture : 0;
}

uint32_t rf_target_samples(uint32_t handle) {
    Target *t = target_of(handle);
    return t ? (uint32_t)t->samples : 0;
}

// Also sets the viewport to the whole target. Handle 0 is the screen. Clears nothing, so a pass can
// leave a target and come back to it.
int32_t rf_target_bind(uint32_t handle) {
    Target *t = target_of(handle);
    if (!g.open || !t) return fail(ERR_ARGUMENT, "unknown render target");
    g.bound = handle;
    glBindFramebuffer(GL_FRAMEBUFFER, t->draw_fbo);
    glViewport(0, 0, t->width, t->height);
    return 1;
}

void rf_target_destroy(uint32_t handle) {
    Target *t = TARGET(handle);
    if (!t) return;
    if (g.bound == handle) rf_target_bind(0);
    free_target(t);
}

static void blit(GLuint from, GLuint to, int w, int h, int to_w, int to_h) {
    glBindFramebuffer(GL_READ_FRAMEBUFFER, from);
    glBindFramebuffer(GL_DRAW_FRAMEBUFFER, to);
    glBlitFramebuffer(0, 0, w, h, 0, 0, to_w, to_h, GL_COLOR_BUFFER_BIT, w == to_w && h == to_h ? GL_NEAREST : GL_LINEAR);
}

// Copies the first width x height pixels of `from` into `to`, averaging samples. from == to updates
// a multisampled target's own texture.
int32_t rf_target_resolve(uint32_t from, uint32_t to, uint32_t width, uint32_t height) {
    Target *a = target_of(from), *b = target_of(to);
    if (!g.open || !a || !b) return fail(ERR_ARGUMENT, "unknown render target");
    if (width > (uint32_t)a->width || height > (uint32_t)a->height || width > (uint32_t)b->width || height > (uint32_t)b->height)
        return fail(ERR_ARGUMENT, "resolving %ux%u pixels, more than a target has", width, height);
    drain_gl();
    GLboolean scissor = glIsEnabled(GL_SCISSOR_TEST); // it would clip the copy
    glDisable(GL_SCISSOR_TEST);
    int w = (int)width, h = (int)height;
    // ES 3 resolves only between identical formats, so go through the target's own texture first;
    // the copy from there may then convert, for example to a window's BGRA.
    if (a->sample_fbo != a->draw_fbo) blit(a->draw_fbo, a->sample_fbo, a->width, a->height, a->width, a->height);
    if (a != b) blit(a->sample_fbo, b->sample_fbo, w, h, w, h);
    if (scissor) glEnable(GL_SCISSOR_TEST);
    rebind();
    return gl_ok("resolve");
}

void rf_set_viewport(int32_t x, int32_t y, int32_t w, int32_t h) { if (g.open) glViewport(x, y, w, h); }

void rf_set_scissor(int32_t x, int32_t y, int32_t w, int32_t h) {
    if (!g.open) return;
    if (w < 0) { glDisable(GL_SCISSOR_TEST); return; }
    glEnable(GL_SCISSOR_TEST);
    glScissor(x, y, w, h);
}

void rf_clear(float r, float gr, float b, float a, uint32_t depth) {
    if (!g.open) return;
    glClearColor(r, gr, b, a);
    // Clears obey the depth mask, so lift it for this one.
    if (depth && !g.depth_write) glDepthMask(GL_TRUE);
    glClear(GL_COLOR_BUFFER_BIT | (depth ? GL_DEPTH_BUFFER_BIT | GL_STENCIL_BUFFER_BIT : 0));
    if (depth && !g.depth_write) glDepthMask(GL_FALSE);
}

// Depth alone. The clear depth goes back to the far plane, which rf_clear counts on.
void rf_clear_depth(float depth) {
    if (!g.open) return;
    glClearDepthf(depth);
    if (!g.depth_write) glDepthMask(GL_TRUE);
    glClear(GL_DEPTH_BUFFER_BIT);
    if (!g.depth_write) glDepthMask(GL_FALSE);
    glClearDepthf(1.f);
}

uint32_t rf_bound_width(void) { Target *t = target_of(g.bound); return t ? (uint32_t)t->width : 0; }
uint32_t rf_bound_height(void) { Target *t = target_of(g.bound); return t ? (uint32_t)t->height : 0; }

// Reads the bound target top row first, opaque.
int32_t rf_read_pixels(uint8_t *out, size_t len) {
    Target *t = target_of(g.bound);
    if (!g.open || !t) return fail(ERR_ARGUMENT, "no context is open on this thread");
    size_t row = (size_t)t->width * 4, rows = (size_t)t->height;
    if (len != row * rows) return fail(ERR_ARGUMENT, "reading %dx%d pixels into %zu bytes", t->width, t->height, len);
    if (t->sample_fbo != t->draw_fbo && !rf_target_resolve(g.bound, g.bound, (uint32_t)t->width, (uint32_t)t->height)) return 0;
    drain_gl();
    glBindFramebuffer(GL_READ_FRAMEBUFFER, t->sample_fbo);
    glReadPixels(0, 0, t->width, t->height, GL_RGBA, GL_UNSIGNED_BYTE, out);
    rebind();
    if (!gl_ok("read pixels")) return 0;
    for (size_t y = 0; y < rows / 2; y++) {
        uint8_t *a = out + y * row, *b = out + (rows - 1 - y) * row;
        for (size_t x = 0; x < row; x++) { uint8_t s = a[x]; a[x] = b[x]; b[x] = s; }
    }
    for (size_t i = 3; i < len; i += 4) out[i] = 255;
    return 1;
}

static int inside(const Target *t, int32_t x, int32_t y, int32_t w, int32_t h) {
    return x >= 0 && y >= 0 && w > 0 && h > 0 && x < t->width && y < t->height && w <= t->width - x && h <= t->height - y;
}

// Whether the rectangle lies in the target, so callers can check it before they allocate.
int32_t rf_target_covers(uint32_t handle, int32_t x, int32_t y, int32_t w, int32_t h) {
    Target *t = target_of(handle);
    if (!g.open || !t) return fail(ERR_ARGUMENT, "unknown render target");
    return inside(t, x, y, w, h) ? 1 : fail(ERR_ARGUMENT, "reading %dx%d pixels at %d,%d of a %dx%d target", w, h, x, y, t->width, t->height);
}

// Reads any target exactly as stored: bottom row first, alpha included. The bound target stays.
int32_t rf_target_read_raw(uint32_t handle, int32_t x, int32_t y, int32_t w, int32_t h, uint8_t *out, size_t len) {
    if (!rf_target_covers(handle, x, y, w, h)) return 0;
    Target *t = target_of(handle);
    if (len != (size_t)w * (size_t)h * 4) return fail(ERR_ARGUMENT, "reading %dx%d pixels into %zu bytes", w, h, len);
    if (t->sample_fbo != t->draw_fbo && !rf_target_resolve(handle, handle, (uint32_t)t->width, (uint32_t)t->height)) return 0;
    drain_gl();
    glBindFramebuffer(GL_READ_FRAMEBUFFER, t->sample_fbo);
    glReadPixels(x, y, w, h, GL_RGBA, GL_UNSIGNED_BYTE, out);
    rebind();
    return gl_ok("read target");
}

// ---------------------------------------------------------------- Pipeline state and counters

void rf_set_blend(uint32_t mode) {
    if (!g.open) return;
    if (mode == 0) { glDisable(GL_BLEND); return; }
    glEnable(GL_BLEND);
    glBlendEquation(GL_FUNC_ADD);
    if (mode == 4) {
        // Darkens the colour by the source and leaves alpha alone.
        glBlendFuncSeparate(GL_ZERO, GL_ONE_MINUS_SRC_COLOR, GL_ZERO, GL_ONE);
        return;
    }
    // The same factors for alpha, as macroquad does: off-screen layers rely on it.
    glBlendFunc(mode == 2 ? GL_ONE : GL_SRC_ALPHA, mode == 3 ? GL_ONE : GL_ONE_MINUS_SRC_ALPHA);
}

void rf_set_depth(uint32_t test, uint32_t write) {
    if (!g.open) return;
    // GL skips depth writes while the test is off, so writing alone means "always pass".
    if (test || write) glEnable(GL_DEPTH_TEST); else glDisable(GL_DEPTH_TEST);
    glDepthFunc(test ? GL_LEQUAL : GL_ALWAYS);
    glDepthMask(write ? GL_TRUE : GL_FALSE);
    g.depth_write = write ? GL_TRUE : GL_FALSE;
}

void rf_set_color_mask(uint32_t r, uint32_t gr, uint32_t b, uint32_t a) {
    if (g.open) glColorMask(r ? GL_TRUE : GL_FALSE, gr ? GL_TRUE : GL_FALSE, b ? GL_TRUE : GL_FALSE, a ? GL_TRUE : GL_FALSE);
}

void rf_set_cull(uint32_t mode) {
    if (!g.open) return;
    if (mode == 0) { glDisable(GL_CULL_FACE); return; }
    glEnable(GL_CULL_FACE);
    glCullFace(mode == 1 ? GL_BACK : GL_FRONT);
}

void rf_stats_reset(void) { g.draw_calls = g.triangles = 0; }
uint64_t rf_stats_draw_calls(void) { return g.draw_calls; }
uint64_t rf_stats_triangles(void) { return g.triangles; }

// Native experiment. The game has no other SSBO users.
uint32_t rf_compute_create(const char *source, size_t len) {
    if (!g.open || g.software) return fail(ERR_CONTEXT, "compute requires a hardware context");
    GLint major = 0, minor = 0;
    glGetIntegerv(GL_MAJOR_VERSION, &major);
    glGetIntegerv(GL_MINOR_VERSION, &minor);
    if (major < 3 || (major == 3 && minor < 2)) return fail(ERR_CONTEXT, "compute requires OpenGL ES 3.2");
    GLuint shader = compile(GL_COMPUTE_SHADER, source, len);
    if (!shader) return 0;
    GLuint program = glCreateProgram();
    glAttachShader(program, shader);
    glLinkProgram(program);
    glDeleteShader(shader);
    GLint ok = 0;
    glGetProgramiv(program, GL_LINK_STATUS, &ok);
    if (ok) return program;
    char log[4096] = "";
    glGetProgramInfoLog(program, sizeof log, NULL, log);
    glDeleteProgram(program);
    return fail(ERR_SHADER, "compute link: %s", log);
}

int32_t rf_compute(uint32_t program, uint32_t x, uint32_t y, const float *data, size_t n,
                   float *out, size_t count) {
    if (!g.open || !program || !x || !y || !n || !count) return fail(ERR_ARGUMENT, "invalid compute batch");
    GLuint buffers[2] = {0};
    glGenBuffers(2, buffers);
    glBindBufferBase(GL_SHADER_STORAGE_BUFFER, 0, buffers[0]);
    glBufferData(GL_SHADER_STORAGE_BUFFER, n * sizeof(float), data, GL_STREAM_DRAW);
    glBindBufferBase(GL_SHADER_STORAGE_BUFFER, 1, buffers[1]);
    glBufferData(GL_SHADER_STORAGE_BUFFER, count * sizeof(float), NULL, GL_STREAM_READ);
    glUseProgram(program);
    int ok = gl_ok("compute setup");
    if (ok) {
        glDispatchCompute(x, y, 1);
        glMemoryBarrier(GL_BUFFER_UPDATE_BARRIER_BIT);
        ok = gl_ok("compute dispatch");
    }
    if (ok) {
        void *p = glMapBufferRange(GL_SHADER_STORAGE_BUFFER, 0, count * sizeof(float), GL_MAP_READ_BIT);
        if (!p) ok = fail(ERR_GL, "compute readback failed");
        else {
            memcpy(out, p, count * sizeof(float));
            if (!glUnmapBuffer(GL_SHADER_STORAGE_BUFFER)) ok = fail(ERR_GL, "lost compute results");
        }
    }
    glUseProgram(g.program);
    glDeleteBuffers(2, buffers);
    return ok && gl_ok("compute readback");
}
