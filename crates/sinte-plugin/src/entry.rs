//! Entrada CLAP con tres instrumentos (specs 009 y 014): «Sinte», «Sinte Drums» y «Sinte
//! Sampler» en el mismo binario. Escrita con la API segura de `clack` (sin `unsafe`); `clap-wrapper`
//! expone una clase VST3 por cada descriptor de esta fábrica.

use crate::drums::plugin::DrumsPlugin;
use crate::plugin::SintePlugin;
use crate::sampler::plugin::SamplerPlugin;
use clack_plugin::entry::DefaultPluginFactory;
use clack_plugin::entry::prelude::*;
use std::ffi::CStr;

/// Entrada del binario.
pub struct SinteEntry {
    factory: PluginFactoryWrapper<SinteFactory>,
}

/// Fábrica con los tres descriptores.
struct SinteFactory {
    sinte: PluginDescriptor,
    drums: PluginDescriptor,
    sampler: PluginDescriptor,
}

impl Entry for SinteEntry {
    fn new(_bundle_path: Option<&CStr>) -> Result<Self, EntryLoadError> {
        Ok(Self {
            factory: PluginFactoryWrapper::new(SinteFactory {
                sinte: SintePlugin::get_descriptor(),
                drums: DrumsPlugin::get_descriptor(),
                sampler: SamplerPlugin::get_descriptor(),
            }),
        })
    }

    fn declare_factories<'a>(&'a self, builder: &mut EntryFactories<'a>) {
        builder.register_factory(&self.factory);
    }
}

impl PluginFactoryImpl for SinteFactory {
    fn plugin_count(&self) -> u32 {
        3
    }

    fn plugin_descriptor(&self, index: u32) -> Option<&PluginDescriptor> {
        match index {
            0 => Some(&self.sinte),
            1 => Some(&self.drums),
            2 => Some(&self.sampler),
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
        } else if Some(plugin_id) == self.sampler.id() {
            Some(PluginInstance::new::<SamplerPlugin>(
                host_info,
                &self.sampler,
                SamplerPlugin::new_shared,
                SamplerPlugin::new_main_thread,
            ))
        } else {
            None
        }
    }
}
