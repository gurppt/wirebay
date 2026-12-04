//! X11 clipboard for text fields. Requests are asynchronous and bounded.
use crate::{render::Result, text_input::TextField};
use x11rb::{protocol::xproto::*, rust_connection::RustConnection, wrapper::ConnectionExt as _};

pub(crate) struct Clipboard {
    selection: Atom,
    targets: Atom,
    utf8: Atom,
    property: Atom,
    bytes: Vec<u8>,
    pending: Option<(TextField, Timestamp)>,
}

impl Clipboard {
    pub fn new(c: &RustConnection) -> Result<Self> {
        let selection = c.intern_atom(false, b"CLIPBOARD")?;
        let targets = c.intern_atom(false, b"TARGETS")?;
        let utf8 = c.intern_atom(false, b"UTF8_STRING")?;
        let property = c.intern_atom(false, b"WIREBAY_TEXT")?;
        Ok(Self {
            selection: selection.reply()?.atom,
            targets: targets.reply()?.atom,
            utf8: utf8.reply()?.atom,
            property: property.reply()?.atom,
            bytes: Vec::new(),
            pending: None,
        })
    }

    pub fn copy(
        &mut self,
        c: &RustConnection,
        window: Window,
        time: Timestamp,
        text: &str,
    ) -> Result<()> {
        self.bytes = text.as_bytes().to_vec();
        c.set_selection_owner(window, self.selection, time)?;
        Ok(())
    }

    pub fn paste(
        &mut self,
        c: &RustConnection,
        window: Window,
        time: Timestamp,
        field: TextField,
    ) -> Result<()> {
        self.pending = Some((field, time));
        c.convert_selection(window, self.selection, self.utf8, self.property, time)?;
        Ok(())
    }

    pub fn request(&self, c: &RustConnection, e: SelectionRequestEvent) -> Result<()> {
        if e.selection != self.selection {
            return Ok(());
        }
        let property = if e.property == x11rb::NONE {
            e.target
        } else {
            e.property
        };
        let success = if e.target == self.utf8 {
            c.change_property8(
                PropMode::REPLACE,
                e.requestor,
                property,
                self.utf8,
                &self.bytes,
            )?;
            true
        } else if e.target == self.targets {
            c.change_property32(
                PropMode::REPLACE,
                e.requestor,
                property,
                AtomEnum::ATOM,
                &[self.targets, self.utf8],
            )?;
            true
        } else {
            false
        };
        c.send_event(
            false,
            e.requestor,
            EventMask::NO_EVENT,
            SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: e.time,
                requestor: e.requestor,
                selection: e.selection,
                target: e.target,
                property: if success { property } else { x11rb::NONE },
            },
        )?;
        Ok(())
    }

    pub fn receive(
        &mut self,
        c: &RustConnection,
        e: SelectionNotifyEvent,
    ) -> Result<Option<(TextField, String)>> {
        let Some((field, time)) = self.pending else {
            return Ok(None);
        };
        if e.selection != self.selection || e.time != time {
            return Ok(None);
        }
        self.pending = None;
        if e.property != self.property {
            return Ok(None);
        }
        let value = c
            .get_property(true, e.requestor, self.property, self.utf8, 0, 4096)?
            .reply()?;
        if value.type_ != self.utf8 || value.bytes_after != 0 {
            c.delete_property(e.requestor, self.property)?;
            return Ok(None);
        }
        Ok(String::from_utf8(value.value)
            .ok()
            .map(|text| (field, text)))
    }
}
