//! Stand-ins for data other lanes will provide. Structs only: the menus read them and show what is there.

/// One profile of the picker. The saves lane (`wts-save`) fills the list from the stock profile folders.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileEntry {
    pub name: String,
    /// Last save shown under the name, for example "quicksave, Barstow".
    pub last_save: String,
    pub slots: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profiles {
    pub list: Vec<ProfileEntry>,
    /// Index of the profile "Continue" starts from.
    pub current: Option<usize>,
}

/// Player numbers the economy lane fills (bank, level, xp). None until it does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Economy {
    pub money: Option<f64>,
    pub level: Option<u32>,
    pub xp: Option<u32>,
}
