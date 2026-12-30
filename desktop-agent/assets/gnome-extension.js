// Control Desk window bridge. GNOME on Wayland only lets the shell itself list and focus windows,
// so this extension offers those few calls to the agent over the user's own session bus.
const IFACE = `<node><interface name="com.controldesk.Shell">
<method name="List"><arg type="s" direction="out"/></method>
<method name="Focus"><arg type="s" direction="in"/><arg type="b" direction="out"/></method>
<method name="Close"><arg type="s" direction="in"/><arg type="b" direction="out"/></method>
<method name="Keys"><arg type="au" direction="in"/><arg type="b" direction="out"/></method>
<method name="Input"><arg type="s" direction="out"/></method>
<method name="Type"><arg type="s" direction="in"/><arg type="b" direction="out"/></method>
<method name="Press"><arg type="au" direction="in"/><arg type="b" direction="out"/></method>
</interface></node>`;

class Bridge {
    enable() {
        this._keyboard = Clutter.get_default_backend().get_default_seat()
            .create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        this._object = Gio.DBusExportedObject.wrapJSObject(IFACE, this);
        this._object.export(Gio.DBus.session, '/com/controldesk/Shell');
        this._name = Gio.DBus.session.own_name('com.controldesk.Shell', Gio.BusNameOwnerFlags.NONE, null, null);
    }

    disable() {
        this._release();
        Gio.DBus.session.unown_name(this._name);
        this._object.unexport();
        this._object = null;
        this._keyboard = null;
    }

    _windows() {
        return global.get_window_actors().map(actor => actor.meta_window).filter(window =>
            window && !window.is_skip_taskbar() &&
            [Meta.WindowType.NORMAL, Meta.WindowType.DIALOG].includes(window.get_window_type()));
    }

    _find(id) {
        return this._windows().find(window => String(window.get_id()) === id);
    }

    List() {
        const tracker = Shell.WindowTracker.get_default();
        return JSON.stringify(this._windows().map(window => {
            const app = tracker.get_window_app(window);
            const info = app ? app.get_app_info() : null;
            return {
                id: String(window.get_id()),
                pid: window.get_pid(),
                title: window.get_title() || '',
                app: app ? app.get_name() : window.get_wm_class() || '',
                desktop: info ? info.get_filename() : null,
                active: window.has_focus(),
                minimized: window.minimized,
                monitor: window.get_monitor() + 1,
            };
        }));
    }

    Focus(id) {
        const window = this._find(id);
        this._release();
        if (!window)
            return false;
        const others = this._windows().filter(other => other !== window);
        Main.activateWindow(window, global.display.get_current_time_roundtrip());
        // A window still opening, or opened behind the overview, gets the focus from the shell a
        // moment later. For one second, a window that was already here may not take it over.
        let checks = 10;
        this._hold = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 100, () => {
            const taken = others.includes(global.display.focus_window) && this._find(id);
            if (taken)
                Main.activateWindow(taken, global.display.get_current_time_roundtrip());
            if (!taken && --checks > 0)
                return GLib.SOURCE_CONTINUE;
            this._hold = 0;
            return GLib.SOURCE_REMOVE;
        });
        return true;
    }

    _release() {
        if (this._hold)
            GLib.source_remove(this._hold);
        this._hold = 0;
    }

    Close(id) {
        const window = this._find(id);
        if (window)
            window.delete(global.display.get_current_time_roundtrip());
        return !!window;
    }

    Keys(keyvals) {
        const now = GLib.get_monotonic_time();
        keyvals.forEach((key, i) => this._keyboard.notify_keyval(now + i, key, Clutter.KeyState.PRESSED));
        [...keyvals].reverse().forEach((key, i) =>
            this._keyboard.notify_keyval(now + 100 + i, key, Clutter.KeyState.RELEASED));
        return true;
    }

    // How the focused window can receive text: `text` through Type, `x11` through Press after its
    // key codes were mapped in Xwayland, and `keys` only through Keys. While the overview moves, the
    // shell keeps the keyboard: `busy`.
    Input() {
        if (Main.overview.animationInProgress)
            return 'busy';
        if (Main.inputMethod.currentFocus)
            return 'text';
        const window = global.display.focus_window;
        return window && window.get_client_type() === Meta.WindowClientType.X11 ? 'x11' : 'keys';
    }

    Type(text) {
        if (!Main.inputMethod.currentFocus)
            return false;
        Main.inputMethod.commit(text);
        return true;
    }

    // Kernel key codes, which the layout does not need to know.
    Press(codes) {
        const now = GLib.get_monotonic_time();
        for (const code of codes) {
            this._keyboard.notify_key(now, code, Clutter.KeyState.PRESSED);
            this._keyboard.notify_key(now, code, Clutter.KeyState.RELEASED);
        }
        return true;
    }
}
