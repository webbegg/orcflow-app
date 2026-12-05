//! Forms: the controls a view takes input with, and the rows and cards that hold them.
//!
//! rune-kit's own form controls are re-exported here as they are: they already follow the
//! [`Theme`](crate::foundations::Theme)'s kit, so pass `t.k` to their `.build` (and the page's
//! overlay `layer` to the ones that open a popup). The rest are ours, each a builder that ends in
//! `.build(t: Theme) -> El`:
//!
//! ```ignore
//! FormField::new("Name").help("Shown to your team").control(input).build(t)
//! ```
//!
//! A control draws no state of its own: its value, errors and open popup are passed in, and what
//! it does is a callback over the app's state. Callers key what they build. Tests mount pieces
//! with `crate::elements::testing`.

pub mod choice_card;
pub mod dropzone;
pub mod field;
pub mod inline_rename;
pub mod search;
pub mod section;
pub mod segmented;
pub mod setting_row;
pub mod validation;
pub mod value;

pub use rune_kit::{
    Checkbox, ColorPicker, Combobox, ComboboxOption, ComboboxState, DatePicker, DatePickerState, Field, Hsv, NumberField, NumberFieldState,
    RadioGroup, RadioItem, SegmentedControl, Select, ShortcutRecorder, ShortcutRecorderState, Slider, Switch, TextArea, TextInput, TimeField,
    TimeFieldState,
};
