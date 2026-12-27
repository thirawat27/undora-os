//! The windows and the workspaces that the compositor tells about.

use super::*;

/// Workspaces that belong together: those of one screen, or of all.
pub(super) struct SpaceGroup {
    pub(super) handle: space_group::ExtWorkspaceGroupHandleV1,
    pub(super) screens: Vec<u32>,
    pub(super) spaces: Vec<space::ExtWorkspaceHandleV1>,
}

/// What has changed in the list of windows.
#[derive(Debug, Eq, PartialEq)]
enum News {
    Nothing,
    Titles,
    More,
}

impl News {
    fn between(before: &[Window], now: &[Window]) -> Self {
        if before == now {
            return Self::Nothing;
        }
        let is_same = |(before, now): (&Window, &Window)| {
            Window { title: String::new(), ..before.clone() }
                == Window { title: String::new(), ..now.clone() }
        };
        let is_same = before.len() == now.len() && before.iter().zip(now).all(is_same);
        if is_same { Self::Titles } else { Self::More }
    }
}

impl Desktop {
    /// Takes over the workspaces. Each screen counts its own from one.
    pub(super) fn list_spaces(&mut self) {
        let mut counts = HashMap::new();
        for (handle, space) in self.spaces.iter_mut().filter(|(_, space)| !space.hidden) {
            let group = self.space_groups.iter().find(|group| group.spaces.contains(handle));
            space.screen = match group.map(|group| &group.screens[..]) {
                Some([screen]) => *screen,
                _ => 0,
            };
            let count = counts.entry(space.screen).or_insert(0);
            *count += 1;
            space.number = *count;
        }
        let seen = self.spaces.iter().filter(|(_, space)| !space.hidden);
        self.shell.spaces = seen.map(|(_, space)| space.clone()).collect();
    }

    /// Takes over the list of windows, in the order in which they were opened.
    pub(super) fn list_windows(&mut self) {
        let mut windows: Vec<Window> = self.windows.values().map(|(_, window)| window.clone()).collect();
        windows.sort_by_key(|window| window.number);
        let news = News::between(&self.shell.windows, &windows);
        if news == News::Nothing {
            return;
        }
        self.shell.windows = windows;
        if news == News::Titles {
            // A page or a film can change its title many times in a second.
            let is_named = self.shell.style.bar_names;
            return self.redraw(|view| match view {
                View::Bar => is_named,
                view => matches!(view, View::Overview | View::Peek),
            });
        }
        self.shell.pictures.retain(|number, _| self.windows.contains_key(number));
        self.shell.share();
        self.shell.follow_programs();
        self.redraw(|view| matches!(view, View::Bar | View::Overview | View::Peek));
    }
}

impl Dispatch<toplevels::ZwlrForeignToplevelManagerV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &toplevels::ZwlrForeignToplevelManagerV1,
        event: toplevels::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let toplevels::Event::Toplevel { toplevel } = event {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
            let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            desktop.windows.insert(number, (toplevel, Window { number, ..Default::default() }));
        }
    }

    event_created_child!(Desktop, toplevels::ZwlrForeignToplevelManagerV1, [
        toplevels::EVT_TOPLEVEL_OPCODE => (toplevel::ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<toplevel::ZwlrForeignToplevelHandleV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        handle: &toplevel::ZwlrForeignToplevelHandleV1,
        event: toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let screen = |output| {
            desktop.screens.iter().find(|(_, known, _)| *known == output).map(|(number, ..)| *number)
        };
        let (came, left) = match &event {
            toplevel::Event::OutputEnter { output } => (screen(output.clone()), None),
            toplevel::Event::OutputLeave { output } => (None, screen(output.clone())),
            _ => (None, None),
        };
        let Some((_, window)) = desktop.windows.values_mut().find(|(known, _)| known == handle) else {
            return;
        };
        match event {
            toplevel::Event::Title { title } => window.title = title,
            toplevel::Event::AppId { app_id } => window.app = app_id,
            toplevel::Event::OutputEnter { .. } | toplevel::Event::OutputLeave { .. } => {
                window.screens.retain(|known| Some(*known) != came && Some(*known) != left);
                window.screens.extend(came);
            }
            toplevel::Event::State { state } => {
                let active = toplevel::State::Activated as u32;
                let is =
                    |wanted: u32| state.as_chunks().0.iter().any(|part| u32::from_ne_bytes(*part) == wanted);
                window.active = is(active);
                window.hidden = is(toplevel::State::Minimized as u32);
            }
            toplevel::Event::Done => desktop.list_windows(),
            toplevel::Event::Closed => {
                let gone = window.clone();
                desktop.windows.retain(|_, (known, _)| known != handle);
                handle.destroy();
                desktop.list_windows();
                desktop.shell.ended(&gone);
            }
            _ => {}
        }
    }
}

impl Dispatch<spaces::ExtWorkspaceManagerV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &spaces::ExtWorkspaceManagerV1,
        event: spaces::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            spaces::Event::Workspace { workspace } => {
                desktop.spaces.push((workspace, Space::default()));
            }
            spaces::Event::WorkspaceGroup { workspace_group: handle } => {
                desktop.space_groups.push(SpaceGroup { handle, screens: Vec::new(), spaces: Vec::new() });
            }
            spaces::Event::Done => {
                desktop.list_spaces();
                desktop.refresh();
            }
            spaces::Event::Finished => {
                desktop.space_manager = None;
                desktop.spaces.clear();
                desktop.space_groups.clear();
                desktop.shell.spaces.clear();
            }
            _ => {}
        }
    }

    event_created_child!(Desktop, spaces::ExtWorkspaceManagerV1, [
        spaces::EVT_WORKSPACE_GROUP_OPCODE => (space_group::ExtWorkspaceGroupHandleV1, ()),
        spaces::EVT_WORKSPACE_OPCODE => (space::ExtWorkspaceHandleV1, ()),
    ]);
}

impl Dispatch<space::ExtWorkspaceHandleV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        handle: &space::ExtWorkspaceHandleV1,
        event: space::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some((_, space)) = desktop.spaces.iter_mut().find(|(known, _)| known == handle) else { return };
        match event {
            space::Event::Name { name } => space.name = name,
            space::Event::State { state: WEnum::Value(state) } => {
                space.active = state.contains(space::State::Active);
                space.hidden = state.contains(space::State::Hidden);
            }
            space::Event::Removed => {
                desktop.spaces.retain(|(known, _)| known != handle);
                handle.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<space_group::ExtWorkspaceGroupHandleV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        handle: &space_group::ExtWorkspaceGroupHandleV1,
        event: space_group::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let screens = &desktop.screens;
        let screen =
            |output| screens.iter().find(|(_, known, _)| *known == output).map(|(number, ..)| *number);
        let Some(group) = desktop.space_groups.iter_mut().find(|group| group.handle == *handle) else {
            return;
        };
        match event {
            space_group::Event::OutputEnter { output } => group.screens.extend(screen(output)),
            space_group::Event::OutputLeave { output } => {
                group.screens.retain(|known| Some(*known) != screen(output.clone()));
            }
            space_group::Event::WorkspaceEnter { workspace } => group.spaces.push(workspace),
            space_group::Event::WorkspaceLeave { workspace } => {
                group.spaces.retain(|known| *known != workspace);
            }
            space_group::Event::Removed => {
                desktop.space_groups.retain(|group| group.handle != *handle);
                handle.destroy();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_alone_changes_little() {
        let window = |title: &str, active| Window { title: title.to_string(), active, ..Default::default() };
        let before = [window("a", true), window("b", false)];
        let news = |now: &[Window]| News::between(&before, now);
        assert_eq!(news(&before), News::Nothing);
        assert_eq!(news(&[window("a", true), window("c", false)]), News::Titles);
        assert_eq!(news(&[window("a", false), window("b", true)]), News::More);
        assert_eq!(news(&before[..1]), News::More);
    }
}
