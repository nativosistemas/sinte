//! Entrada CLAP con dos instrumentos (spec 009, research R3): «Sinte» y «Sinte Drums» en el
//! mismo binario. Escrita con la API segura de `clack` (sin `unsafe`); `clap-wrapper`
//! expone una clase VST3 por cada descriptor de esta fábrica.

use crate::drums::plugin::DrumsPlugin;
use crate::plugin::SintePlugin;
use clack_plugin::entry::DefaultPluginFactory;
use clack_plugin::entry::prelude::*;
use std::ffi::CStr;

/// Entrada del binario.
pub struct SinteEntry {
    factory: PluginFactoryWrapper<SinteFactory>,
}

/// Fábrica con los dos descriptores.
struct SinteFactory {
    sinte: PluginDescriptor,
    drums: PluginDescriptor,
}

impl Entry for SinteEntry {
    fn new(_bundle_path: Option<&CStr>) -> Result<Self, EntryLoadError> {
        Ok(Self {
            factory: PluginFactoryWrapper::new(SinteFactory {
                sinte: SintePlugin::get_descriptor(),
                drums: DrumsPlugin::get_descriptor(),
            }),
        })
    }

    fn declare_factories<'a>(&'a self, builder: &mut EntryFactories<'a>) {
        builder.register_factory(&self.factory);
    }
}

impl PluginFactoryImpl for SinteFactory {
    fn plugin_count(&self) -> u32 {
        2
    }

    fn plugin_descriptor(&self, index: u32) -> Option<&PluginDescriptor> {
        match index {
            0 => Some(&self.sinte),
            1 => Some(&self.drums),
            _ => None,
        }
    }

    fn create_plugin<'a>(
        &'a self,
        host_info: HostInfo<'a>,
        plugin_id: &CStr,
    ) -> Option<PluginInstance<'a>> {
        if Some(plugin_id) == self.sinte.id() {
            Some(PluginInstance::new::<SintePlugin>(
                host_info,
                &self.sinte,
                SintePlugin::new_shared,
                SintePlugin::new_main_thread,
            ))
        } else if Some(plugin_id) == self.drums.id() {
            Some(PluginInstance::new::<DrumsPlugin>(
                host_info,
                &self.drums,
                DrumsPlugin::new_shared,
                DrumsPlugin::new_main_thread,
            ))
        } else {
            None
        }
    }
}
