//! Building traditions. Every model can be drawn in each [`Theme`]: the parts ([`crate::parts`])
//! switch wall finish, roof shape and material, doors, windows, trim and props by the scene's
//! theme, and a few landmarks have models of their own per theme ([`crate::desert`],
//! [`crate::asian`]). Footprints, heights, the mill's hub and the yards stay the same in every
//! theme, so the game can swap them freely.

use crate::Mat;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Theme {
    /// Timber, plaster and stone under steep gable roofs.
    #[default]
    Default,
    /// Mud brick and whitewash, flat roofs behind parapets, vaults, domes, arches, palm wood.
    Desert,
    /// Post-and-beam halls on stone bases, curved tile roofs with upturned eaves, lattice screens.
    Asian,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Default, Theme::Desert, Theme::Asian];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Default => "default",
            Theme::Desert => "desert",
            Theme::Asian => "asian",
        }
    }

    pub fn parse(s: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|t| t.name() == s)
    }

    pub fn next(self) -> Theme {
        Theme::ALL[(Theme::ALL.iter().position(|&t| t == self).unwrap_or(0) + 1) % Theme::ALL.len()]
    }

    /// The material a shape of `mat` gets in this theme: desert stone is sandstone and its rock
    /// warm, its yards sand, its green the olive of palms, its slate roofs cloth shades; East Asian
    /// tile and slate are dark fired tile.
    pub fn swap(self, mat: Mat) -> Mat {
        match (self, mat) {
            (Theme::Desert, Mat::Stone) => Mat::Sandstone,
            (Theme::Desert, Mat::Rock) => Mat::Sandrock,
            (Theme::Desert, Mat::Yard) => Mat::Sand,
            (Theme::Desert, Mat::Leaves) => Mat::Palm,
            (Theme::Desert, Mat::Slate) => Mat::Canvas,
            (Theme::Asian, Mat::Tile | Mat::Slate) => Mat::DarkTile,
            _ => mat,
        }
    }
}
