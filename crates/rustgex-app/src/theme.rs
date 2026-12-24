//! A small palette lifted from the visual language of Debuggex: muted blue
//! chrome, warm literal boxes, charcoal connectors and tinted capture groups.

pub const BLUE: u32 = 0x3f6e9c;
pub const BLUE_DARK: u32 = 0x2f5a84;
pub const BLUE_LINK: u32 = 0x3f6f9c;
pub const NAV_INK: u32 = 0xffffff;
pub const SUBBAR: u32 = 0xa9a9a9;
pub const SUBBAR_BORDER: u32 = 0x8b8b8b;
pub const PAGE: u32 = 0xf7f7f7;
pub const CARD: u32 = 0xebebeb;
pub const CARD_BORDER: u32 = 0xbcbcbc;
pub const WHITE: u32 = 0xffffff;
pub const INK: u32 = 0x1e2a36;
pub const MUTED: u32 = 0x69737e;
pub const BORDER_LIGHT: u32 = 0xd5d9dd;
pub const ALERT_BG: u32 = 0xdff0d8;
pub const ALERT_BORDER: u32 = 0xbdd8b1;
pub const ALERT_INK: u32 = 0x3c763d;
pub const SUCCESS: u32 = 0x14823c;
pub const SUCCESS_BG: u32 = 0xe5f4e8;
pub const DANGER: u32 = 0xc5292f;
pub const DANGER_BG: u32 = 0xfdf0ef;
pub const WARNING: u32 = 0xaa6b12;
pub const WARNING_BG: u32 = 0xfff7e4;
pub const AMBER_BG: u32 = 0xf0dfb9;
pub const AMBER_BORDER: u32 = 0xc9a96a;
pub const HOVER: u32 = 0xf1f5f9;
/// Text selection background, sampled from Debuggex's grey Ace selection.
pub const SELECTION: u32 = 0xd7d7d7;

/// Soft backgrounds and readable foregrounds for capture-group highlights.
pub const CAPTURE_BG: [u32; 6] = [0xdbeafe, 0xfce7f3, 0xede9fe, 0xffedd5, 0xeee4d8, 0xd5f5ee];
pub const CAPTURE_FG: [u32; 6] = [0x1e4976, 0x9d174d, 0x5b21b6, 0x9a3412, 0x6b4423, 0x115e59];
