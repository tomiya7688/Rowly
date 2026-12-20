//! GUI adapterが共有するcommand登録・実行契約。実際の画面への接続はGUI側で行う。

mod context;
mod core;
mod registry;

pub use context::{CommandContext, CommandFocus, CommandMode, CommandScope};
pub use core::{
    CoreCommand, CoreCommandText, core_command_definitions, core_command_text, core_key_hint,
    format_key_hint,
};
pub use registry::{
    CommandDefinition, CommandDispatchError, CommandRegistry, CommandRegistryError,
};
