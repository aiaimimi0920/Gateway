//! Registered edits cannot accept the provider's nearest-size resampling. Use
//! a documented 1K output grid and one integer translation in both directions.
//! https://ai.google.dev/gemini-api/docs/image-generation#aspect_ratios_and_image_size

use super::Operation;

const GRIDS: [(&str, u32, u32); 14] = [
    ("1:1", 1024, 1024),
    ("1:4", 512, 2048),
    ("1:8", 352, 2816),
    ("2:3", 832, 1248),
    ("3:2", 1248, 832),
    ("3:4", 864, 1152),
    ("4:1", 2048, 512),
    ("4:3", 1152, 864),
    ("4:5", 895, 1120),
    ("5:4", 1120, 895),
    ("8:1", 2816, 352),
    ("9:16", 756, 1344),
    ("16:9", 1344, 756),
    ("21:9", 1493, 640),
];

#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub ratio: &'static str,
    pub wire: (u32, u32),
    pub source: (u32, u32),
    pub origin: (u32, u32),
}

impl Grid {
    pub(super) fn select(source: (u32, u32), operation: Operation) -> Option<Self> {
        let (w, h) = source;
        if w.min(h) < 16 {
            return None;
        }
        let (ratio, width, height) = GRIDS
            .into_iter()
            .filter(|&(_, x, y)| x >= w && y >= h)
            // Hard mask API minimum applies to the actual registered input.
            .filter(|&(_, x, y)| operation != Operation::Mask || x.min(y) >= 512)
            .min_by_key(|&(_, x, y)| {
                // Minimize proportional aspect mismatch, symmetrically in both axes.
                let a = u64::from(x) * u64::from(h);
                let b = u64::from(y) * u64::from(w);
                a.abs_diff(b) * 1_000_000 / a.max(b)
            })?;
        Some(Self {
            ratio,
            wire: (width, height),
            source,
            origin: ((width - w) / 2, (height - h) / 2),
        })
    }

    pub(super) fn padded(self) -> bool {
        self.wire != self.source
    }
}

#[test]
fn gemini_image_edits_choose_the_closest_fitting_1k_grid_without_upgrading() {
    for (ratio, w, h) in GRIDS {
        let exact = Grid::select((w, h), Operation::Layers).unwrap();
        assert_eq!(exact.ratio, ratio);
        assert_eq!(exact.origin, (0, 0));
        assert!(!exact.padded());
    }
    let wide = Grid::select((1279, 719), Operation::Mask).unwrap();
    assert_eq!(wide.ratio, "16:9");
    assert_eq!(wide.origin, (32, 18));
    assert_eq!(
        Grid::select((250, 2000), Operation::Mask).unwrap().ratio,
        "1:4"
    );
    assert!(Grid::select((250, 2600), Operation::Mask).is_none());
    assert!(Grid::select((1920, 1080), Operation::Layers).is_none());
    assert!(Grid::select((15, 500), Operation::Extract).is_none());
}
