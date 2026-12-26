"""Optional surfaceless wgpu-native probe; no Roadfolk build or system install."""

from pathlib import Path

import wgpu
from wgpu.backends import wgpu_native


# Odd width forces padding. The clear alpha and RGB are deliberately different.
SIZE = (65, 32, 1)
PITCH = 512
CLEAR = (200, 150, 100, 177)
BLEND = {
    'color': {'src_factor': 'zero', 'dst_factor': 'one-minus-src'},
    'alpha': {'src_factor': 'zero', 'dst_factor': 'one'},
}


def check(device, module, samples):
    shadow = samples == 4
    target = {'format': 'rgba8unorm'}
    if shadow:
        target['blend'] = BLEND
    pipeline = device.create_render_pipeline(
        layout='auto', vertex={'module': module, 'entry_point': 'triangle'},
        fragment={'module': module, 'entry_point': 'shadow' if shadow else 'pack', 'targets': [target]},
        multisample={'count': samples}, depth_stencil={
            'format': 'depth24plus-stencil8', 'depth_write_enabled': not shadow, 'depth_compare': 'less-equal',
        })
    attachment = wgpu.TextureUsage.RENDER_ATTACHMENT
    output = device.create_texture(size=SIZE, format='rgba8unorm', usage=attachment | wgpu.TextureUsage.COPY_SRC)
    color = device.create_texture(size=SIZE, format='rgba8unorm', sample_count=4, usage=attachment) if shadow else output
    depth = device.create_texture(size=SIZE, format='depth24plus-stencil8', sample_count=samples, usage=attachment)
    stage = device.create_buffer(size=PITCH * SIZE[1], usage=wgpu.BufferUsage.COPY_DST | wgpu.BufferUsage.MAP_READ)
    for i, tag in enumerate([128, 214, 249] if not shadow else [None]):
        encoder = device.create_command_encoder()
        render = encoder.begin_render_pass(color_attachments=[{
            'view': color.create_view(), 'resolve_target': output.create_view() if shadow else None,
            'load_op': 'clear', 'clear_value': [c / 255 for c in CLEAR], 'store_op': 'store',
        }], depth_stencil_attachment={
            'view': depth.create_view(), 'depth_load_op': 'clear', 'depth_clear_value': 1,
            'depth_store_op': 'discard', 'stencil_read_only': True,
        })
        render.set_pipeline(pipeline)
        render.draw(3 if shadow else 6, first_vertex=i * 6)
        render.end()
        encoder.copy_texture_to_buffer({'texture': output}, {'buffer': stage, 'bytes_per_row': PITCH}, SIZE)
        device.queue.submit([encoder.finish()])
        stage.map_sync(wgpu.MapMode.READ)
        data = bytes(stage.read_mapped())
        stage.unmap()

        def pixel(x, y):
            at = y * PITCH + x * 4
            return tuple(data[at:at + 4])

        expected = (160, 90, 40, 177) if shadow else (177, 63, 191, tag)
        for x, y, rgba in [(32, 16, expected), (5, 1, expected), (5, 30, CLEAR)]:
            if pixel(x, y) != rgba:
                raise RuntimeError(f'{samples}x ({x},{y}): {pixel(x, y)} != {rgba}')
        if shadow and not any(160 < pixel(x, 16)[0] < 200 for x in range(SIZE[0])):
            raise RuntimeError('No partially covered edge in MSAA resolve')
        print(f'{samples}x readback OK: {expected}')


def main():
    adapter = wgpu.gpu.request_adapter_sync()
    print('wgpu-native', wgpu_native.__version__, adapter.info)
    if adapter.info['backend_type'] != 'Vulkan' or adapter.info['adapter_type'] not in ('IntegratedGPU', 'DiscreteGPU'):
        raise RuntimeError('Expected hardware Vulkan, not a software fallback')
    device = adapter.request_device_sync()
    module = device.create_shader_module(code=Path(__file__).with_name('parts.wgsl').read_text())
    for samples in (1, 4):
        check(device, module, samples)


if __name__ == '__main__':
    main()
