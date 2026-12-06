use super::*;

impl App {
    pub(super) fn verify_model(&mut self) {
        if self.worker.is_some()
            || self.pending_delivery.is_some()
            || !matches!(self.coordinator.phase(), Phase::Idle | Phase::Ready)
        {
            return;
        }
        let path = match self
            .form_settings()
            .and_then(|settings| policy::profile_path(&settings, &self.resources))
        {
            Ok(path) => path,
            Err(error) => {
                self.message = error;
                self.refresh();
                return;
            }
        };
        self.cancellation = Cancellation::new();
        let cancellation = self.cancellation.clone();
        self.message =
            "Verifying the selected local engine and model… Your current transcript is kept."
                .into();
        self.spawn(self.coordinator.generation(), move || WorkerResult::Check(
            EngineManifest::load_validated(&path, &cancellation).map(|_| ())
                .map_err(|_| "Selected profile could not be verified. Check the model and custom path; no recording started.".into())
        ));
        self.refresh();
    }

    pub(super) fn choose_profile(&mut self) {
        if self.worker.is_some()
            || self.pending_delivery.is_some()
            || !matches!(self.coordinator.phase(), Phase::Idle | Phase::Ready)
        {
            return;
        }
        unsafe {
            let panel: Retained<AnyObject> = msg_send![class!(NSOpenPanel), openPanel];
            let _: () = msg_send![&panel, setCanChooseDirectories: Bool::NO];
            let _: () = msg_send![&panel, setAllowsMultipleSelection: Bool::NO];
            let _: () =
                msg_send![&panel, setTitle: &*NSString::from_str("Choose a local engine profile")];
            let _: () = msg_send![&panel, setPrompt: &*NSString::from_str("Use profile")];
            let kinds = ui::array(&[NSString::from_str("json").as_ref()]);
            let _: () = msg_send![&panel, setAllowedFileTypes: &*kinds];
            let chosen = panel.clone();
            let completion = block2::RcBlock::new(move |response: isize| {
                if response != 1 {
                    return;
                }
                let url: Option<Retained<AnyObject>> = msg_send![&chosen, URL];
                let Some(url) = url else {
                    return;
                };
                let path: Option<Retained<NSString>> = msg_send![&url, path];
                let Some(path) = path else {
                    return;
                };
                STATE.with(|state| {
                    if let Some(app) = state
                        .borrow_mut()
                        .as_mut()
                        .filter(|app| app.page == Page::Settings && !app.quitting)
                    {
                        if let Some(field) = &app.profile_field {
                            let _: () = msg_send![field, setStringValue: &*path];
                        }
                        if let Some(picker) = &app.model_picker {
                            let _: () = msg_send![picker, selectItemAtIndex: 3isize];
                        }
                        app.message =
                            "Profile selected. Verify it now, then save when ready.".into();
                        app.refresh();
                    }
                });
            });
            // A sheet returns immediately; a modal run loop would reenter STATE
            // while the action delegate still holds its mutable borrow.
            let _: () = msg_send![&panel, beginSheetModalForWindow: &*self.window, completionHandler: &*completion];
        }
    }
    pub(super) fn save_settings(&mut self) {
        if self.worker.is_some()
            || self.pending_delivery.is_some()
            || !matches!(self.coordinator.phase(), Phase::Idle | Phase::Ready)
        {
            self.message = "Stop or cancel the current session before changing Settings.".into();
            self.refresh();
            return;
        }
        let proposed = match self.form_settings() {
            Ok(proposed) => proposed,
            Err(error) => {
                self.message = error;
                self.refresh();
                return;
            }
        };
        let name = match policy::shortcut_name(&proposed.shortcut) {
            Ok(name) => name,
            Err(error) => {
                self.message = error;
                self.refresh();
                return;
            }
        };
        let shortcut = match name.parse() {
            Ok(shortcut) => shortcut,
            Err(_) => {
                self.message = "Invalid shortcut. Nothing was saved.".into();
                self.refresh();
                return;
            }
        };
        let had_hotkey = self.hotkey.is_some();
        let registered = match &mut self.hotkey {
            Some(hotkey) => hotkey.replace(shortcut),
            None => {
                GlobalHotkey::new(&self.main, shortcut).map(|hotkey| self.hotkey = Some(hotkey))
            }
        };
        if registered.is_err() {
            self.message =
                "Shortcut is already in use. Previous shortcut and settings retained.".into();
            self.refresh();
            return;
        }
        if self.store.save(&proposed).is_err() {
            let restored = had_hotkey
                && policy::shortcut_name(&self.settings.shortcut)
                    .ok()
                    .and_then(|name| name.parse().ok())
                    .is_some_and(|previous| {
                        self.hotkey
                            .as_mut()
                            .expect("registered hotkey")
                            .replace(previous)
                            .is_ok()
                    });
            if !restored {
                self.hotkey = None;
            }
            self.message = if restored {
                "Settings could not be saved. Previous shortcut restored."
            } else {
                "Settings could not be saved. Shortcut disabled; use the menu."
            }
            .into();
            self.refresh();
            return;
        }
        self.settings = proposed;
        self.settings_invalid = false;
        self.message = "Settings saved. Microphone is requested only on Record. Supported editors use Accessibility or guarded Paste; other destinations use Review / Copy.".into();
        self.refresh();
    }

    fn form_settings(&self) -> Result<Settings, String> {
        let picker = self
            .model_picker
            .as_ref()
            .ok_or("Open Settings to configure the engine.")?;
        let mut proposed = self.settings.clone();
        unsafe {
            let index: isize = msg_send![picker, indexOfSelectedItem];
            proposed.model = match index {
                0 => Model::Base,
                1 => Model::Tiny,
                2 => Model::Small,
                _ => Model::Custom,
            };
            let field = self.profile_field.as_ref().expect("settings field");
            let path: Retained<NSString> = msg_send![field, stringValue];
            proposed.engine_profile_path = path.to_string();
            let insertion: isize = msg_send![
                self.insertion_button.as_ref().expect("settings toggle"),
                state
            ];
            proposed.automatic_insertion = insertion == 1;
            for (picker, value) in [
                (
                    &self.duration_picker,
                    &mut proposed.maximum_duration_seconds,
                ),
                (&self.timeout_picker, &mut proposed.worker_timeout_seconds),
            ] {
                let selected: Retained<AnyObject> = msg_send![
                    picker.as_ref().ok_or("Recording limits are unavailable.")?,
                    selectedItem
                ];
                let tag: isize = msg_send![&selected, tag];
                *value = u32::try_from(tag).map_err(|_| "Choose a valid recording limit.")?;
            }
            let selection: isize = msg_send![
                self.shortcut_picker.as_ref().expect("shortcut picker"),
                indexOfSelectedItem
            ];
            let Some(name) = usize::try_from(selection)
                .ok()
                .and_then(|index| self.shortcut_names.get(index))
            else {
                return Err("Choose a valid shortcut.".into());
            };
            if let Some((_, key_code, modifiers)) =
                policy::SHORTCUTS.iter().find(|(title, _, _)| title == name)
            {
                proposed.shortcut = wisper_core::Shortcut {
                    key_code: *key_code,
                    modifiers: *modifiers,
                };
            }
        }
        proposed.validate().map_err(|_| "Invalid settings. Custom profiles need an absolute manifest path. Nothing was saved.".to_owned())?;
        Ok(proposed)
    }
}
