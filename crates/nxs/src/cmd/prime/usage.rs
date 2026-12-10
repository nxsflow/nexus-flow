//! How `nxs prime` shows the usage part (RFC 0003, "`nxs prime`", "The usage"). The texts are
//! the seam's, [`Engine::usage`]; `tests/prime_usage.rs` holds the output against each module's
//! RFC.
//!
//! [`Engine::usage`]: nexus_flow_facade::Engine::usage

use nexus_flow_facade::ModuleUsage;
use serde::Serialize;

use crate::output::Style;

/// One module's usage text as JSON: `{module, text}`.
#[derive(Debug, Serialize)]
pub struct Usage {
    module: &'static str,
    text: &'static str,
}

impl From<&ModuleUsage> for Usage {
    fn from(usage: &ModuleUsage) -> Self {
        Usage {
            module: usage.module,
            text: usage.text,
        }
    }
}

/// "# Using nxs", then one H2 per module with its text, and a blank line before the next part.
pub fn markdown(usage: &[Usage]) -> String {
    let mut text = String::from("# Using nxs\n\n");
    for module in usage {
        text.push_str(&format!("## {}\n\n{}\n\n", module.module, module.text));
    }
    text
}

/// "Using nxs" as a screen's title, then each module's name in bold over its text, and a blank
/// line before the next part.
pub fn pretty(usage: &[Usage], style: &Style) -> String {
    let mut text = format!("{}\n\n", style.title("Using nxs"));
    for module in usage {
        text.push_str(&format!(
            "{}\n{}\n\n",
            style.key(module.module),
            module.text
        ));
    }
    text
}
