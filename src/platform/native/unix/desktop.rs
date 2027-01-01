use super::super::host;
use super::{instance, Code, Events, Signal};
use crate::{
    domain::launch::Launch,
    preferences::{Preferences, Shortcut},
};
use host::Bindings;
use iced::futures::channel::mpsc::{unbounded, UnboundedReceiver};

pub(crate) struct Desktop {
    pub tray: bool,
    pub keys: [bool; 4],
    events: Events,
    bindings: Option<Bindings>,
    pub service: host::Service,
    _instance: instance::Owner,
}

impl Desktop {
    pub fn rebind(&self, index: usize, key: Shortcut) -> bool {
        let Some(bindings) = &self.bindings else {
            return false;
        };
        self.events.unbounded_send(Signal::Rebound(bindings.replace(index, key))).is_ok()
    }
}

pub(crate) fn connect(
    first: Launch,
    prefs: Preferences,
) -> Result<Option<(Desktop, UnboundedReceiver<Signal>)>, Code> {
    let (events, stream) = unbounded();
    let action = first.forward().ok_or(Code::InvalidSelection)?;
    let Some(owner) =
        instance::claim(&super::base()?, action, events.clone()).map_err(|_| Code::WindowFailed)?
    else {
        return Ok(None);
    };
    let service = host::Service::new(prefs, events.clone())?;
    let bindings = if service.system_shortcuts() { None } else { Bindings::open(events.clone()) };
    let keys = std::array::from_fn(|i| {
        bindings.as_ref().is_some_and(|keys| prefs.global()[i]!=Shortcut::NONE && keys.replace(i, prefs.global()[i]))
    });
    Ok(Some((Desktop { keys, tray: false, events, bindings, service, _instance: owner }, stream)))
}
