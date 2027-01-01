//! Typing the commands of skills, such as `/code-review`, into the window the user is in.
//!
//! Only text is typed. Enter is never pressed, so the user sends the message.

use super::*;

/// Shortcuts of a group are stored next to those of skills, with this in front of its ID.
pub(crate) const GROUP_TARGET: &str = "group:";

/// Whether this system lets UASM type into other windows.
pub(crate) const SUPPORTED: bool = cfg!(windows);

/// The window that has the keyboard.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FocusedWindow {
    pub(crate) handle: isize,
    pub(crate) title: String,
    /// The program's file name without its extension, in lower case.
    pub(crate) program: String,
    /// It is a window of UASM itself.
    pub(crate) own: bool,
}

const TERMINALS: [&str; 11] = [
    "windowsterminal",
    "conhost",
    "openconsole",
    "cmd",
    "powershell",
    "pwsh",
    "alacritty",
    "wezterm-gui",
    "mintty",
    "warp",
    "tabby",
];

/// The agent in a window: an app of its own, or one that a terminal names in its title.
pub(crate) fn agent_in_window(window: &FocusedWindow) -> Option<&'static str> {
    const APPS: [&str; 8] = [
        "claude",
        "codex",
        "cursor",
        "windsurf",
        "opencode",
        "antigravity",
        "kiro",
        "trae",
    ];
    if let Some(app) = APPS.into_iter().find(|app| window.program == *app) {
        return Some(app);
    }
    if TERMINALS.contains(&window.program.as_str()) {
        // Claude Code puts this sign in front of the title it gives a terminal.
        if window.title.starts_with('✳') {
            return Some("claude");
        }
        let title = window.title.to_lowercase();
        return ["claude", "codex", "gemini", "opencode", "copilot", "qwen"]
            .into_iter()
            .find(|agent| {
                title
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == *agent)
            });
    }
    launcher::agent_in_title(&window.title).map(|(id, _)| id)
}

/// What the user would type for these skills, with a space at the end. Codex mentions a skill
/// by its declared name; other agents have a command with the name of its folder.
pub(crate) fn command_text(agent_id: &str, skills: &[&Skill]) -> String {
    skills
        .iter()
        .map(|skill| {
            let (sign, name) = if agent_id == "codex" {
                ('$', skill.name.clone())
            } else {
                let folder = Path::new(&skill.path).file_name().unwrap_or_default();
                ('/', folder.to_string_lossy().to_string())
            };
            // Names come from other people; a line break would send the message.
            let name = name.chars().filter(|c| !c.is_control()).collect::<String>();
            format!("{sign}{name} ")
        })
        .collect()
}

/// Everything needed to say what can be typed into one window.
pub(crate) struct Commands {
    pub(crate) skills: Vec<Skill>,
    pub(crate) groups: Vec<presets::Preset>,
    /// The agent UASM recognizes in the window.
    pub(crate) window_agent: Option<&'static str>,
    default_agent: String,
    /// The agent the user chose for a skill, by skill ID.
    chosen_agents: HashMap<String, String>,
    agents: Vec<Agent>,
    installations: Vec<(String, String, PathBuf)>,
}

impl Commands {
    pub(crate) fn load(window: &FocusedWindow) -> Result<Self, String> {
        let storage =
            storage_path()?.ok_or_else(|| "Choose central skill storage first".to_string())?;
        let conn = db()?;
        let agents = detect_agents()?;
        Ok(Self {
            skills: scan_central_skills(&skills_root(&storage))?,
            groups: presets::get_groups()?,
            window_agent: agent_in_window(window),
            default_agent: default_agent_id(&conn, &agents)?,
            chosen_agents: chosen_agents(&conn)?,
            installations: installed_paths(&conn)?,
            agents,
        })
    }

    /// The agent that gets the command of a skill or group.
    pub(crate) fn agent(&self, target: &str) -> Result<&Agent, String> {
        let id = match self.window_agent {
            Some(id) => id,
            None => self
                .chosen_agents
                .get(target)
                .unwrap_or(&self.default_agent),
        };
        self.agents
            .iter()
            .find(|agent| agent.id == id)
            .ok_or_else(|| "Choose a default agent in Shortcuts first".to_string())
    }

    /// The name of a skill or group, and its skills that are active in the agent.
    fn active(&self, agent: &Agent, target: &str) -> Result<(String, Vec<&Skill>), String> {
        let (what, wanted) = match target.strip_prefix(GROUP_TARGET) {
            Some(id) => {
                let group = self
                    .groups
                    .iter()
                    .find(|group| group.id.to_string() == id)
                    .ok_or_else(|| "The group of this shortcut no longer exists".to_string())?;
                (
                    format!("the group \"{}\"", group.name),
                    group.skill_ids.clone(),
                )
            }
            None => {
                let skill = self
                    .skills
                    .iter()
                    .find(|skill| skill.id == target)
                    .ok_or_else(|| {
                        "The skill of this shortcut is not in the library".to_string()
                    })?;
                (format!("\"{}\"", skill.name), vec![target.to_string()])
            }
        };
        let active = self
            .skills
            .iter()
            .filter(|skill| wanted.contains(&skill.id))
            .filter(|skill| {
                ["enabled", "installed"].contains(&skill_status(&self.installations, agent, skill))
            })
            .collect();
        Ok((what, active))
    }

    pub(crate) fn can_type(&self, target: &str) -> bool {
        self.agent(target)
            .and_then(|agent| self.active(agent, target))
            .is_ok_and(|(_, active)| !active.is_empty())
    }
}

/// The command text for a skill or group, in the agent of this window. An error says why
/// nothing can be typed.
pub(crate) fn text_for(target: &str, window: &FocusedWindow) -> Result<String, String> {
    let commands = Commands::load(window)?;
    let agent = commands.agent(target)?;
    let (what, active) = commands.active(agent, target)?;
    if active.is_empty() {
        return Err(format!(
            "Nothing was typed, because {what} is not active in {}. Turn it on for this agent, or choose another default agent in Shortcuts.",
            agent.name
        ));
    }
    Ok(command_text(&agent.id, &active))
}

#[cfg(not(windows))]
pub(crate) fn window_area(_: &FocusedWindow) -> Option<(i32, i32, i32, i32)> {
    None
}

#[cfg(not(windows))]
pub(crate) fn wait_for_released_keys() -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn bring_to_front(_: &FocusedWindow) -> Result<(), String> {
    Err("Typing into other apps only works on Windows".into())
}

/// The left, top, right and bottom of the window on the screen.
#[cfg(windows)]
pub(crate) fn window_area(window: &FocusedWindow) -> Option<(i32, i32, i32, i32)> {
    use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::GetWindowRect};
    let mut area = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // Safe: Windows checks the handle and fills the given structure.
    let found = unsafe { GetWindowRect(window.handle as _, &mut area) } != 0;
    found.then_some((area.left, area.top, area.right, area.bottom))
}

/// Gives the keyboard back to a window. This only works while UASM has it.
#[cfg(windows)]
pub(crate) fn bring_to_front(window: &FocusedWindow) -> Result<(), String> {
    use std::{thread::sleep, time::Duration};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
    // Safe: Windows checks the handle, also of a window that is closed by now.
    unsafe { SetForegroundWindow(window.handle as _) };
    for _ in 0..50 {
        if unsafe { GetForegroundWindow() } as isize == window.handle {
            // The app still has to put the cursor back into its text field.
            sleep(Duration::from_millis(60));
            return Ok(());
        }
        sleep(Duration::from_millis(10));
    }
    Err("The app you were in could not be brought back to the front".into())
}

/// Waits until no key is held: together with a held Ctrl, every letter would be another
/// shortcut.
#[cfg(windows)]
pub(crate) fn wait_for_released_keys() -> Result<(), String> {
    use std::{thread::sleep, time::Duration, time::Instant};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let started = Instant::now();
    // From Backspace on; the codes before it are mouse buttons.
    while (0x08..=0xfe).any(|key| unsafe { GetAsyncKeyState(key) } < 0) {
        if started.elapsed() > Duration::from_secs(3) {
            return Err("Nothing was typed, because a key was still held down".into());
        }
        sleep(Duration::from_millis(10));
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn focused_window() -> FocusedWindow {
    FocusedWindow::default()
}

#[cfg(not(windows))]
pub(crate) fn type_into(_: &FocusedWindow, _: &str) -> Result<(), String> {
    Err("Typing into other apps only works on Windows".into())
}

#[cfg(windows)]
pub(crate) fn focused_window() -> FocusedWindow {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId},
    };
    // Safe: every buffer is passed with its real length, and the process handle is closed.
    unsafe {
        let handle = GetForegroundWindow();
        if handle.is_null() {
            return FocusedWindow::default();
        }
        let mut title = [0u16; 512];
        let length = GetWindowTextW(handle, title.as_mut_ptr(), title.len() as i32);
        let mut process_id = 0;
        GetWindowThreadProcessId(handle, &mut process_id);
        let mut path = [0u16; 1024];
        let mut path_length = path.len() as u32;
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process.is_null() {
            path_length = 0;
        } else {
            if QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut path_length) == 0 {
                path_length = 0;
            }
            CloseHandle(process);
        }
        let path = String::from_utf16_lossy(&path[..path_length as usize]);
        FocusedWindow {
            handle: handle as isize,
            title: String::from_utf16_lossy(&title[..length.max(0) as usize]),
            program: Path::new(&path)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase(),
            own: process_id == std::process::id(),
        }
    }
}

/// Types text once the keys of the shortcut are released.
#[cfg(windows)]
pub(crate) fn type_into(window: &FocusedWindow, text: &str) -> Result<(), String> {
    use std::{thread::sleep, time::Duration};
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
            SendInput,
        },
        WindowsAndMessaging::GetForegroundWindow,
    };
    wait_for_released_keys()?;
    let units = text.encode_utf16().collect::<Vec<_>>();
    // In small parts, because a terminal can lose keys that arrive all at once.
    for part in units.chunks(16) {
        if unsafe { GetForegroundWindow() } as isize != window.handle {
            return Err("Typing stopped, because another window came to the front".into());
        }
        let inputs = part
            .iter()
            .flat_map(|unit| [(*unit, 0), (*unit, KEYEVENTF_KEYUP)])
            .map(|(unit, up)| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: unit,
                        dwFlags: KEYEVENTF_UNICODE | up,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            })
            .collect::<Vec<_>>();
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        if sent as usize != inputs.len() {
            return Err("Windows did not let UASM type into this window".into());
        }
        sleep(Duration::from_millis(8));
    }
    Ok(())
}
