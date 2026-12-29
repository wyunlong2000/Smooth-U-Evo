//! Per-user, interactive logon. No password, elevated token or startup helper.
use super::{exe, wrong, Done, APPROVED, RUN};
use smooth_core::APP;
use smooth_platform::util;
use std::path::Path;
use windows::core::{Result, BSTR};
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Startup {
    Off,
    Normal,
    Fast,
}

struct Schedule {
    root: ITaskFolder,
    user: String,
    name: BSTR,
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn definition(user: &str, file: &Path) -> String {
    let user = escape(user);
    let command = escape(&file.to_string_lossy());
    format!(
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Smooth-U-Evo interactive logon</Description></RegistrationInfo>
<Triggers><LogonTrigger><UserId>{user}</UserId><Delay>PT0S</Delay></LogonTrigger></Triggers>
<Principals><Principal id="User"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority></Settings>
<Actions Context="User"><Exec><Command>{command}</Command><Arguments>--logon</Arguments></Exec></Actions></Task>"#
    )
}

impl Schedule {
    fn connect() -> Result<Self> {
        unsafe {
            let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let empty = VARIANT::default();
            service.Connect(&empty, &empty, &empty, &empty)?;
            let user = format!("{}\\{}", service.ConnectedDomain()?, service.ConnectedUser()?);
            let name = BSTR::from(format!("Smooth-U-Evo - Fast logon - {}", user.replace('\\', "-")));
            Ok(Self { root: service.GetFolder(&BSTR::from("\\"))?, user, name })
        }
    }
    fn existing(&self) -> Result<Option<IRegisteredTask>> {
        unsafe {
            match self.root.GetTask(&self.name) {
                Ok(task) if task.Xml()?.to_string().contains("<Description>Smooth-U-Evo interactive logon</Description>") => Ok(Some(task)),
                Ok(_) => Err(wrong("Task name already in use")),
                Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(None),
                Err(e) => Err(e),
            }
        }
    }
    fn register(&self, file: &Path, flags: TASK_CREATION) -> Result<IRegisteredTask> {
        let empty = VARIANT::default();
        let xml = BSTR::from(definition(&self.user, file));
        unsafe { self.root.RegisterTask(&self.name, &xml, flags.0, &empty, &empty, TASK_LOGON_INTERACTIVE_TOKEN, &empty) }
    }
    fn remove(&self) -> Done {
        unsafe { self.root.DeleteTask(&self.name, 0) }
    }
}

pub fn autostart() -> Startup {
    if Schedule::connect().and_then(|s| s.existing()).ok().flatten().is_some_and(|t| unsafe { t.Enabled().is_ok_and(|b| b.as_bool()) }) {
        return Startup::Fast;
    }
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    if !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
        Startup::Normal
    } else {
        Startup::Off
    }
}

pub fn set_autostart(mode: Startup) -> Done {
    let schedule = Schedule::connect()?;
    let task = schedule.existing()?;
    let previous = util::reg_text(HKEY_CURRENT_USER, RUN, APP);
    if mode == Startup::Fast {
        let flags = if task.is_some() { TASK_UPDATE } else { TASK_CREATE };
        schedule.register(&exe(), flags)?;
    }
    if mode == Startup::Normal {
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe().display()))?;
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
            if mode == Startup::Fast && task.is_none() {
                schedule.remove()?;
            }
            return Err(wrong("Could not remove Smooth-U-Evo from Run"));
        }
    }
    if mode != Startup::Fast && task.is_some() {
        if let Err(e) = schedule.remove() {
            if let Some(old) = previous {
                util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &old)?;
            } else {
                util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
            }
            return Err(e);
        }
    }
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    Ok(())
}

pub(super) fn relocate(file: &Path) -> Done {
    if let Ok(s) = Schedule::connect() {
        if s.existing()?.is_some_and(|t| unsafe { t.Enabled().is_ok_and(|b| b.as_bool()) }) {
            s.register(file, TASK_UPDATE)?;
        }
    }
    Ok(())
}

#[test]
fn task_is_interactive_and_escapes_paths() {
    let xml = definition("PC\\A&B", Path::new(r"D:\A & B\中文\smooth.exe"));
    assert!(xml.contains("PC\\A&amp;B"));
    assert!(xml.contains(r"<Command>D:\A &amp; B\中文\smooth.exe</Command>"));
    assert!(xml.contains("<Delay>PT0S</Delay>"));
    assert!(xml.contains("<RunLevel>LeastPrivilege</RunLevel>"));
}

#[test]
#[ignore = "Checks Windows Task Scheduler using a temporary disabled test task"]
fn scheduler_roundtrip() -> Result<()> {
    unsafe {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let mut s = Schedule::connect()?;
        s.name = BSTR::from(format!("Smooth-U-Evo - disabled test - {}", std::process::id()));
        assert!(s.existing()?.is_none());
        s.register(&exe(), TASK_CREATION(TASK_CREATE.0 | TASK_DISABLE.0))?;
        let check = s.existing().and_then(|t| t.ok_or_else(|| wrong("not found"))?.Enabled());
        s.remove()?;
        assert!(!check?.as_bool());
        assert!(s.existing()?.is_none());
    }
    Ok(())
}
