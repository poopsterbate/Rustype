//! Small subset of libibus-1.0. All calls run on its GLib main loop.
//! Text, property and table constructors return floating references which
//! the containing IBus object or the engine update function takes over.
use super::abi::Obj;
use std::ffi::c_char;
#[link(name = "ibus-1.0")]
unsafe extern "C" {
    pub fn ibus_text_new_from_string(text: *const c_char) -> Obj;
    pub fn ibus_engine_commit_text(engine: Obj, text: Obj);
    pub fn ibus_engine_update_preedit_text_with_mode(
        engine: Obj,
        text: Obj,
        cursor: u32,
        visible: i32,
        mode: i32,
    );
    pub fn ibus_engine_update_auxiliary_text(engine: Obj, text: Obj, visible: i32);
    pub fn ibus_engine_update_lookup_table(engine: Obj, table: Obj, visible: i32);
    pub fn ibus_engine_hide_lookup_table(engine: Obj);
    pub fn ibus_engine_hide_auxiliary_text(engine: Obj);
    pub fn ibus_lookup_table_new(size: u32, cursor: u32, visible: i32, round: i32) -> Obj;
    pub fn ibus_lookup_table_append_candidate(table: Obj, text: Obj);
    pub fn ibus_lookup_table_set_orientation(table: Obj, direction: i32);
    pub fn ibus_lookup_table_set_cursor_pos(table: Obj, position: u32);
    pub fn ibus_prop_list_new() -> Obj;
    pub fn ibus_prop_list_append(list: Obj, prop: Obj);
    pub fn ibus_property_new(
        name: *const c_char,
        kind: i32,
        label: Obj,
        icon: *const c_char,
        tip: Obj,
        sensitive: i32,
        visible: i32,
        state: i32,
        sub: Obj,
    ) -> Obj;
    pub fn ibus_engine_register_properties(engine: Obj, list: Obj);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    pub fn g_signal_handlers_disconnect_matched(
        engine: Obj,
        mask: u32,
        signal: u32,
        detail: u32,
        closure: Obj,
        func: Obj,
        data: Obj,
    ) -> u32;
}
#[link(name = "opencc")]
unsafe extern "C" {
    pub fn opencc_open(path: *const c_char) -> Obj;
    pub fn opencc_close(handle: Obj) -> i32;
    pub fn opencc_convert_utf8(handle: Obj, text: *const c_char, size: usize) -> *mut c_char;
    pub fn opencc_convert_utf8_free(text: *mut c_char);
}
