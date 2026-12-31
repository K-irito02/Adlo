//! Adlo component facade.
//!
//! Application code imports components from this module rather than calling
//! upstream `rune-kit` builders directly. The upstream aliases preserve the
//! pinned component types (Button, IconButton, Input, Select, Checkbox, Radio,
//! Switch, Badge, Card, Divider, Dialog, Menu, Tooltip, Toast, Tree, Table);
//! the `widgets` module builds the Adlo-styled facade on top of design tokens.

pub use rune_kit::{
    Badge, Button, Card, Checkbox, Dialog, Divider, IconButton, Menu, RadioGroup as Radio, Select,
    Switch, Table, TextInput as Input, Toast, Tooltip, Tree,
};

pub mod preview;
pub mod widgets;
