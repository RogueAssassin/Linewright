//! Restrictions set by an administrator for managed computers. A normal computer has none.
//!
//! Windows reads the registry key HKLM\\SOFTWARE\\Policies\\Linewright (Group Policy or Intune);
//! macOS and Linux read a policy.json that only an administrator can write. Both places can only
//! be changed with administrator rights, and a policy can only take things away. See docs/IT.md.

use std::sync::OnceLock;

/// What a policy asked for. `None` means it said nothing.
#[derive(Default, Clone, Copy)]
struct Asked {
    managed: Option<bool>,
    updates: Option<bool>,
    commands: Option<bool>,
    packages: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Policy {
    /// An administrator has set a policy on this computer.
    pub managed: bool,
    /// Ask GitHub for new versions and install them.
    pub updates: bool,
    /// Start other programs: Run, build systems and Code Diagnostics.
    pub commands: bool,
    /// Install packages, and load packages other than the built-in ones.
    pub packages: bool,
}

const OPEN: Policy = Policy { managed: false, updates: true, commands: true, packages: true };
/// What "managed" means on its own, and what an unreadable policy falls back to.
const LOCKED: Policy = Policy { managed: true, updates: false, commands: false, packages: false };

fn resolve(asked: Asked) -> Policy {
    let base = if asked.managed == Some(true) { LOCKED } else { OPEN };
    let any = asked.managed.is_some() || asked.updates.is_some() || asked.commands.is_some() || asked.packages.is_some();
    Policy {
        managed: asked.managed == Some(true) || any,
        updates: asked.updates.unwrap_or(base.updates),
        commands: asked.commands.unwrap_or(base.commands),
        packages: asked.packages.unwrap_or(base.packages),
    }
}

impl Policy {
    /// Whether a command is turned off.
    pub fn blocks(&self, command: &str) -> bool {
        match command {
            "check_for_updates" | "toggle_update_check" => !self.updates,
            "build" | "build_with" | "code_diagnostics_analyze" => !self.commands,
            "install_package" | "add_package_folder" => !self.packages,
            _ => false,
        }
    }

    /// The restrictions in words, for the About window.
    pub fn summary(&self) -> String {
        let off: Vec<&str> = [(self.updates, "updates"), (self.commands, "running programs"), (self.packages, "extra packages")].iter().filter(|(on, _)| !on).map(|(_, n)| *n).collect();
        match (self.managed, off.is_empty()) {
            (false, _) => "None (this computer is not managed)".into(),
            (true, true) => "Managed, nothing turned off".into(),
            (true, false) => format!("Managed: {} turned off", off.join(", ")),
        }
    }
}

/// The policy for this run, read once.
pub fn current() -> Policy {
    static POLICY: OnceLock<Policy> = OnceLock::new();
    *POLICY.get_or_init(|| {
        // lets IT try the locked-down editor without setting a policy; it can only restrict
        if std::env::var_os("LINEWRIGHT_MANAGED").is_some_and(|v| v == "1") {
            return LOCKED;
        }
        system()
    })
}

#[cfg(windows)]
fn system() -> Policy {
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, subkey: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut u32, size: *mut u32) -> i32;
    }
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    const DWORD_ONLY: u32 = 0x10;
    const NOT_FOUND: i32 = 2;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide("SOFTWARE\\Policies\\Linewright");
    let mut broken = false;
    let mut read = |name: &str| {
        let name = wide(name);
        let (mut data, mut size) = (0u32, 4u32);
        // SAFETY: the strings end in a zero, and data and size describe one u32
        let status = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), DWORD_ONLY, std::ptr::null_mut(), &mut data, &mut size) };
        broken |= status != 0 && status != NOT_FOUND;
        (status == 0).then_some(data != 0)
    };
    let asked = Asked { managed: read("Managed"), updates: read("AllowUpdates"), commands: read("AllowCommands"), packages: read("AllowPackages") };
    if broken {
        LOCKED
    } else {
        resolve(asked)
    }
}

#[cfg(not(windows))]
fn system() -> Policy {
    let path = if cfg!(target_os = "macos") { "/Library/Application Support/Linewright/policy.json" } else { "/etc/linewright/policy.json" };
    match std::fs::read_to_string(path) {
        Ok(text) => from_json(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => OPEN,
        Err(_) => LOCKED,
    }
}

/// Anything that can't be understood locks the editor down rather than opening it up.
#[cfg(any(test, not(windows)))]
fn from_json(text: &str) -> Policy {
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str(text) else { return LOCKED };
    let mut asked = Asked::default();
    for (key, value) in &map {
        let Some(value) = value.as_bool() else { return LOCKED };
        match key.as_str() {
            "managed" => asked.managed = Some(value),
            "allow_updates" => asked.updates = Some(value),
            "allow_commands" => asked.commands = Some(value),
            "allow_packages" => asked.packages = Some(value),
            _ => return LOCKED,
        }
    }
    resolve(asked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_policy_leaves_everything_on() {
        assert_eq!(from_json("{}"), OPEN);
    }

    #[test]
    fn managed_turns_everything_off_unless_allowed() {
        assert_eq!(from_json(r#"{"managed": true}"#), LOCKED);
        let p = from_json(r#"{"managed": true, "allow_commands": true}"#);
        assert!(p.commands && !p.updates && !p.packages);
        assert!(!p.blocks("build") && p.blocks("check_for_updates") && p.blocks("install_package") && !p.blocks("save"));
    }

    #[test]
    fn a_policy_that_cannot_be_read_locks_down() {
        for bad in ["", "not json", r#"{"allow_update": false}"#, r#"{"managed": "yes"}"#] {
            assert_eq!(from_json(bad), LOCKED, "{bad}");
        }
    }
}
