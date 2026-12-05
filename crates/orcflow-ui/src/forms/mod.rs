//! Forms: the controls a view takes input with, and the rows and cards that hold them.
//!
//! rune-kit's own form controls are re-exported here as they are: they already follow the
//! [`Theme`](crate::foundations::Theme)'s kit, so pass `t.k` to their `.build` (and the page's
//! overlay `layer` to the ones that open a popup). Give a kit date or time field its key through
//! its own `.key(..)`, before `.build`: without one it names its inner parts from a counter in
//! its state, so a state made in the view renames them every frame and the cursor flickers over
//! them. The rest are ours, each a builder that ends in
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

pub use choice_card::{ChoiceCard, ChoiceCards};
pub use dropzone::Dropzone;
pub use field::FormField;
pub use inline_rename::{InlineRename, RenameState};
pub use search::{FilterField, SearchField};
pub use section::FormSection;
pub use segmented::ReservedSegmented;
pub use setting_row::{ManagedRow, SettingRow, ToggleRow};
pub use validation::{Rule, Validation, all_pass, first_error};
pub use value::{QuietSelect, ValueButton};

pub use rune_kit::{
    Checkbox, ColorPicker, Combobox, ComboboxOption, ComboboxState, DateField, DateFieldState, DatePicker, DatePickerState, DateValue, Field, Hsv,
    NumberField, NumberFieldState, RadioGroup, RadioItem, SegmentedControl, Select, SelectAppearance, ShortcutRecorder, ShortcutRecorderState,
    Slider, Switch, TextArea, TextInput, TimeField, TimeFieldState, TimeValue,
};
