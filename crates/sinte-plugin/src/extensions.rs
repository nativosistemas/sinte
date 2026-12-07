//! Extensiones CLAP del hilo principal: puertos de audio y de notas, parámetros y estado.

use crate::params::{
    at_index, from_host_id, host_id, host_name, host_range, host_value_to_text, is_enum,
    is_stepped, module, text_to_host_value, to_host,
};
use crate::plugin::SinteMainThread;
use crate::state::{decode_into, encode};
use clack_extensions::audio_ports::{
    AudioPortFlags, AudioPortInfo, AudioPortInfoWriter, AudioPortType, PluginAudioPortsImpl,
};
use clack_extensions::note_ports::{
    NoteDialect, NoteDialects, NotePortInfo, NotePortInfoWriter, PluginNotePortsImpl,
};
use clack_extensions::params::{
    ParamDisplayWriter, ParamInfo, ParamInfoFlags, ParamInfoWriter, PluginMainThreadParams,
};
use clack_extensions::state::PluginStateImpl;
use clack_plugin::events::io::{InputEvents, OutputEvents};
use clack_plugin::prelude::*;
use clack_plugin::stream::{InputStream, OutputStream};
use clack_plugin::utils::{ClapId, Cookie};
use std::ffi::CStr;
use std::fmt::Write as _;
use std::io::Write as _;

impl PluginAudioPortsImpl for SinteMainThread<'_> {
    fn count(&self, is_input: bool) -> u32 {
        u32::from(!is_input)
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut AudioPortInfoWriter) {
        if is_input || index != 0 {
            return;
        }
        writer.set(&AudioPortInfo {
            id: ClapId::new(0),
            name: b"Main Out",
            channel_count: 2,
            flags: AudioPortFlags::IS_MAIN,
            port_type: Some(AudioPortType::STEREO),
            in_place_pair: None,
        });
    }
}

impl PluginNotePortsImpl for SinteMainThread<'_> {
    fn count(&self, is_input: bool) -> u32 {
        u32::from(is_input)
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut NotePortInfoWriter) {
        if !is_input || index != 0 {
            return;
        }
        writer.set(&NotePortInfo {
            id: ClapId::new(0),
            name: b"Notes In",
            supported_dialects: NoteDialects::CLAP | NoteDialects::MIDI,
            preferred_dialect: Some(NoteDialect::Clap),
        });
    }
}

/// Indicadores CLAP de un parámetro: todos se pueden automatizar.
fn param_flags(id: sinte_core::ParamId) -> ParamInfoFlags {
    let mut flags = ParamInfoFlags::IS_AUTOMATABLE;
    if is_stepped(id) {
        flags |= ParamInfoFlags::IS_STEPPED;
    }
    if is_enum(id) {
        flags |= ParamInfoFlags::IS_ENUM;
    }
    flags
}

impl PluginMainThreadParams for SinteMainThread<'_> {
    fn count(&self) -> u32 {
        u32::try_from(sinte_core::ParamId::COUNT).unwrap_or(0)
    }

    fn get_info(&self, param_index: u32, info: &mut ParamInfoWriter) {
        let Some(id) = at_index(param_index) else {
            return;
        };
        let Some(clap_id) = ClapId::from_raw(host_id(id)) else {
            return;
        };
        let (min_value, max_value, default_value) = host_range(id);
        info.set(&ParamInfo {
            id: clap_id,
            flags: param_flags(id),
            cookie: Cookie::empty(),
            name: host_name(id).as_bytes(),
            module: module(id).as_bytes(),
            min_value,
            max_value,
            default_value,
        });
    }

    fn get_value(&self, param_id: ClapId) -> Option<f64> {
        let id = from_host_id(param_id.get())?;
        Some(to_host(id, self.shared.params.get(id)))
    }

    fn value_to_text(
        &self,
        param_id: ClapId,
        value: f64,
        writer: &mut ParamDisplayWriter,
    ) -> std::fmt::Result {
        let text = from_host_id(param_id.get())
            .and_then(|id| host_value_to_text(id, value))
            .ok_or(std::fmt::Error)?;
        writer.write_str(&text)
    }

    fn text_to_value(&self, param_id: ClapId, text: &CStr) -> Option<f64> {
        text_to_host_value(from_host_id(param_id.get())?, text.to_str().ok()?)
    }

    /// Con el plugin desactivado, el anfitrión sincroniza los parámetros por aquí.
    fn flush(&self, input: &InputEvents, output: &mut OutputEvents) {
        self.shared.apply_host_params(input);
        self.shared.notify_host(output, 0);
    }
}

impl PluginStateImpl for SinteMainThread<'_> {
    fn save(&self, output: &mut OutputStream) -> Result<(), PluginError> {
        output.write_all(&encode(&self.shared.params))?;
        Ok(())
    }

    fn load(&self, input: &mut InputStream) -> Result<(), PluginError> {
        decode_into(input, &self.shared.params)
            .map_err(|_| PluginError::Message("estado de Sinte no válido"))?;
        // El anfitrión relee los valores tras cargar: no hay que avisarle uno a uno.
        self.shared.sync.mark_all_known(&self.shared.params);
        Ok(())
    }
}
