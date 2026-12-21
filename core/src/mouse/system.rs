//! A Mouse Properties snapshot. Unreadable controls are disabled (None).
//! Keep the actual numbers even between slider stops. Opening the window or
//! changing a different control must never round a Windows setting.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Values {
    pub swapped: Option<bool>,
    /// Longest interval between two clicks, in milliseconds.
    pub double_click: Option<u32>,
    /// Windows' 1 through 20, independent of acceleration.
    pub speed: Option<u32>,
    /// Zero or one is off. Otherwise the number of pointers in the trail.
    pub trails: Option<u32>,
    pub snap: Option<bool>,
    /// First threshold, second threshold and acceleration, as one setting.
    pub acceleration: Option<[i32; 3]>,
    pub shadow: Option<bool>,
}

/// Sample values for headless renders. The live sheet starts from a read.
impl Default for Values {
    fn default() -> Self {
        Self {
            swapped: Some(false),
            double_click: Some(500),
            speed: Some(10),
            trails: Some(0),
            snap: Some(false),
            acceleration: Some([6, 10, 1]),
            shadow: Some(true),
        }
    }
}
