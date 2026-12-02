//! Messages that tell a person what to do next. An action named here must be a button that is
//! on screen in the state that shows the message (checked by the app's tests).

/// A save was refused because the settings folder looks lost.
pub const LOST_SAVE_REFUSED: &str = "Your settings folder looks lost, so nothing was saved. Choose first: Apply the group's settings to bring yours back, or Share this computer's settings as they are.";

/// Sharing was refused because the settings folder looks lost.
pub const LOST_SHARE_REFUSED: &str = "This computer's settings look lost, so they were not shared. Choose Share this computer's settings as they are to remove those files for every computer, or Apply the group's settings.";

/// Choosing between two settings needs the add-ons here saved (or the group's applied) first.
pub const ADDONS_NOT_SAVED: &str =
    "The add-ons here differ from the group's and are not saved. Save add-ons first, then choose again.";

/// The group's settings snapshot is empty.
pub const GROUP_SETTINGS_EMPTY: &str = "The group's settings are empty, so your settings here were left alone. Save add-ons if yours should become the group's instead.";

/// A save was attempted while a settings conflict waits.
pub const CONFLICT_FIRST: &str = "Choose what to do about the settings conflict first.";

/// An unsaved-add-ons or conflict answer was attempted while another choice is open.
pub const KEEP_FIRST: &str =
    "The group's settings changed too. Choose between the two sets of settings first.";
