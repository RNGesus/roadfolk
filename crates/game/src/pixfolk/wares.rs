//! The twenty ware images are small enough to load on first use. Neither camera
//! needs to wait for the other figures before showing what a carrier is holding.
use super::{DENSITY, Sprite};
use sim::Ware;

const ANCHOR: (f32, f32) = (13., 22.);

pub struct WareArt {
    pub sprite: Sprite,
    /// World pixels between the ware's anchor and its seat on the saddle.
    pub pack_lift: f32,
}

impl WareArt {
    pub fn load() -> [WareArt; Ware::COUNT] {
        let strip = decode();
        let width = strip.width as usize;
        let height = strip.height as usize / Ware::COUNT;
        // Keep individual textures and their mip chains, as with the map bake.
        std::array::from_fn(|i| {
            let rgba = &strip.bytes[i * width * height * 4..(i + 1) * width * height * 4];
            Self {
                sprite: Sprite::pixel(width, height, rgba, ANCHOR, DENSITY),
                pack_lift: pack_lift(rgba, width),
            }
        })
    }
}

fn decode() -> macroquad::texture::Image {
    let png = include_bytes!("../../../../assets/wares.png");
    macroquad::texture::Image::from_file_with_format(png, None).expect("pixel ware strip")
}

/// Let one outline texel overlap the rack. Match the walk shader's 0.45
/// alpha cutoff and measure on the CPU before uploading to the GPU.
fn pack_lift(rgba: &[u8], width: usize) -> f32 {
    rgba.chunks_exact(4 * width)
        .rposition(|row| row.iter().skip(3).step_by(4).any(|&a| a >= 115))
        .map_or(0., |y| (y as f32 - ANCHOR.1) / DENSITY)
}

#[cfg(test)]
pub(super) fn images() -> Vec<super::Image> {
    use vox::props;
    // Carriers bear loads nearly as wide as themselves.
    (0..props::WARES.len())
        .map(|i| super::render(&props::ware(i), props::WARE_DETAIL / 2., None))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn bake_ware_strip() {
        let path = std::env::var("WARE_STRIP").expect("output path");
        let frames = images();
        let (w, h) = (frames[0].width, frames[0].height);
        assert_eq!(frames.len(), Ware::COUNT);
        let mut bytes = Vec::with_capacity(w * h * 4 * frames.len());
        // export_png flips the rows.
        for im in frames.iter().rev() {
            assert_eq!((im.width, im.height, im.anchor), (w, h, ANCHOR));
            for row in im.rgba.chunks_exact(w * 4).rev() {
                bytes.extend_from_slice(row);
            }
        }
        macroquad::texture::Image {
            bytes,
            width: w as u16,
            height: (h * frames.len()) as u16,
        }
        .export_png(&path);
    }

    #[test]
    fn every_load_matches_the_bake_and_rests_on_the_saddle() {
        let strip = decode();
        let frames = images();
        assert_eq!(frames.len(), Ware::COUNT);
        for (i, im) in frames.iter().enumerate() {
            let label = vox::props::WARES[i];
            assert_eq!(im.anchor, ANCHOR, "{label}");
            assert_eq!(im.width, strip.width as usize);
            assert_eq!(im.height * Ware::COUNT, strip.height as usize);
            let size = im.rgba.len();
            assert!(
                im.rgba == strip.bytes[i * size..(i + 1) * size],
                "rebake {label} at slot {i}"
            );
            let rack = ANCHOR.1 + pack_lift(&im.rgba, im.width) * DENSITY;
            let mut bottom = 0;
            for (p, texel) in im.rgba.as_chunks::<4>().0.iter().enumerate() {
                if texel[3] < 115 {
                    continue;
                }
                let row = p / im.width;
                assert!(row as f32 <= rack, "{label} cuts through the rack");
                if ((p % im.width) as f32 + 0.5 - ANCHOR.0).abs() <= 3. {
                    bottom = bottom.max(row + 1);
                }
            }
            assert!(bottom as f32 >= rack, "{label} floats over the rack");
        }
    }
}
