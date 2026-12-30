// Independent X11 client for platform_tests.blood. Not linked into the game.
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <iconv.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static Display *display;
static Window window;
static Atom clipboard, utf8;

static int paste(int latin) {
    Atom property = XInternAtom(display, "TEST_PROPERTY", False);
    Atom formats = XInternAtom(display, "TARGETS", False);
    Atom wanted[] = {formats, latin ? XA_STRING : utf8};
    for (int i = 0; i < 2; i++) {
        XConvertSelection(display, clipboard, wanted[i], property, window, CurrentTime);
        XEvent event;
        do { XNextEvent(display, &event); } while (event.type != SelectionNotify);
        if (!event.xselection.property) {
            if (!i || !latin) return 1;
            printf("refused");
            return 0;
        }
        Atom kind;
        int format;
        unsigned long count, remaining;
        unsigned char *data = NULL;
        if (XGetWindowProperty(display, window, property, 0, 9999, True, AnyPropertyType,
                               &kind, &format, &count, &remaining, &data) != Success) return 1;
        if (!i) printf("%lu ", count);
        else if (format == 8) {
            if (latin) for (unsigned long j = 0; j < count; j++) printf("%02x", data[j]);
            else fwrite(data, 1, count, stdout);
        }
        XFree(data);
    }
    return 0;
}

static int type_unicode(Window target) {
    int width;
    KeySym *saved = XGetKeyboardMapping(display, 245, 3, &width);
    if (!saved || width <= 0) return 1;
    KeySym keys[] = {0x07e1, 0x06c1, 0x01002605};
    XChangeKeyboardMapping(display, 245, 1, keys, 3);
    XSync(display, False);
    for (unsigned code = 245; code <= 247; code++) {
        XEvent key = {.xkey = {.type = KeyPress, .window = target,
                              .root = DefaultRootWindow(display), .keycode = code}};
        XSendEvent(display, target, False, KeyPressMask, &key);
    }
    XSync(display, False);
    // The parent closes stdin after consuming the keystrokes.
    struct pollfd input = {.fd = STDIN_FILENO, .events = POLLIN};
    poll(&input, 1, 5000);
    XChangeKeyboardMapping(display, 245, width, saved, 3);
    XSync(display, False);
    XFree(saved);
    return 0;
}

static int hold(Window previous, const char *mode, char *text) {
    Atom target = utf8;
    size_t size = strlen(text);
    char converted[1024];
    if (!strcmp(mode, "latin")) {
        iconv_t conv = iconv_open("ISO-8859-1", "UTF-8");
        if (conv == (iconv_t)-1) return 1;
        char *to = converted;
        size_t space = sizeof converted;
        size_t result = iconv(conv, &text, &size, &to, &space);
        iconv_close(conv);
        if (result == (size_t)-1) return 1;
        target = XA_STRING;
        size = sizeof converted - space;
        text = converted;
    }
    XEvent close = {.xclient = {.type = ClientMessage, .window = previous, .format = 32,
        .message_type = XInternAtom(display, "WM_PROTOCOLS", False)}};
    close.xclient.data.l[0] = XInternAtom(display, "WM_DELETE_WINDOW", False);
    XSendEvent(display, previous, False, NoEventMask, &close);
    XSetSelectionOwner(display, clipboard, window, CurrentTime);
    XSync(display, False);
    puts("ready");
    fflush(stdout);
    if (!strcmp(mode, "mute")) { pause(); return 0; }
    for (;;) {
        XEvent event;
        XNextEvent(display, &event);
        if (event.type != SelectionRequest) continue;
        XSelectionRequestEvent *r = &event.xselectionrequest;
        Atom property = r->target == target ? r->property : None;
        if (property) XChangeProperty(display, r->requestor, property, target, 8,
                                      PropModeReplace, (unsigned char *)text, (int)size);
        XEvent reply = {.xselection = {.type = SelectionNotify, .requestor = r->requestor,
            .selection = r->selection, .target = r->target, .property = property, .time = r->time}};
        XSendEvent(display, r->requestor, False, NoEventMask, &reply);
        XFlush(display);
    }
}

int main(int argc, char **argv) {
    if (argc != 3 || !(display = XOpenDisplay(NULL))) return 1;
    alarm(20);
    clipboard = XInternAtom(display, "CLIPBOARD", False);
    utf8 = XInternAtom(display, "UTF8_STRING", False);
    window = XCreateSimpleWindow(display, DefaultRootWindow(display), 0, 0, 8, 8, 0, 0, 0);
    Window previous = XGetSelectionOwner(display, clipboard);
    if (!previous) return 1;
    if (!strcmp(argv[1], "paste")) return paste(0);
    if (!strcmp(argv[1], "paste_latin")) return paste(1);
    if (!strcmp(argv[1], "type_unicode")) return type_unicode(previous);
    return hold(previous, argv[1], argv[2]);
}
