use core::any::TypeId;
use std::{boxed::Box, vec::Vec};

use crate::App;

/// A named unit that configures an application with systems, resources,
/// messages, observers, or other plugins.
pub trait Plugin: Send + Sync + 'static {
    fn build(&self, app: &mut App);
    fn name(&self) -> &str {
        core::any::type_name::<Self>()
    }
    fn is_unique(&self) -> bool {
        true
    }
    fn ready(&self, _app: &App) -> bool {
        true
    }
    fn finish(&self, _app: &mut App) {}
    fn cleanup(&self, _app: &mut App) {}
    #[doc(hidden)]
    fn plugin_type_id(&self) -> TypeId {
        TypeId::of::<Self>()
    }
}

impl<F> Plugin for F
where
    F: Fn(&mut App) + Send + Sync + 'static,
{
    fn build(&self, app: &mut App) {
        self(app);
    }
}

/// Ordered plugin composition. Groups are configured as Rust values and
/// applied once to an application; they are not ECS entities or schedules.
pub trait PluginGroup: Sized + 'static {
    fn build(self) -> PluginGroupBuilder;

    fn name() -> String {
        core::any::type_name::<Self>().to_string()
    }

    fn set<P: Plugin>(self, plugin: P) -> PluginGroupBuilder {
        self.build().set(plugin)
    }
}

type Install = Box<dyn FnOnce(&mut App)>;

/// Input accepted by [`App::add_plugins`](crate::App::add_plugins).
///
/// Implementations are provided for plugins, plugin groups, and tuples of
/// plugin inputs. The marker parameter keeps plugin and group implementations
/// distinct while allowing the same type to implement both traits.
pub trait Plugins<Marker>: private::Plugins<Marker> {}

impl<Marker, T> Plugins<Marker> for T where T: private::Plugins<Marker> {}

#[doc(hidden)]
pub struct PluginMarker;
#[doc(hidden)]
pub struct PluginGroupMarker;
#[doc(hidden)]
pub struct PluginsTupleMarker;

pub(crate) mod private {
    use variadics_please::all_tuples;

    use super::{App, Plugin, PluginGroup, PluginGroupMarker, PluginMarker, PluginsTupleMarker};

    pub trait Plugins<Marker> {
        fn add_to_app(self, app: &mut App);
    }

    impl<P: Plugin> Plugins<PluginMarker> for P {
        fn add_to_app(self, app: &mut App) {
            app.add_plugin(self);
        }
    }

    impl<P: PluginGroup> Plugins<PluginGroupMarker> for P {
        fn add_to_app(self, app: &mut App) {
            self.build().finish(app);
        }
    }

    impl Plugins<(PluginsTupleMarker,)> for () {
        fn add_to_app(self, _app: &mut App) {}
    }

    macro_rules! impl_plugin_tuples {
        ($(#[$meta:meta])* $(($plugin:ident, $marker:ident)),+ $(,)?) => {
            $(#[$meta])*
            impl<$($plugin, $marker),+> Plugins<(PluginsTupleMarker, $($marker,)+)> for ($($plugin,)+)
            where
                $($plugin: Plugins<$marker>,)+
            {
                #[allow(non_snake_case)]
                fn add_to_app(self, app: &mut App) {
                    let ($($plugin,)+) = self;
                    $($plugin.add_to_app(app);)+
                }
            }
        };
    }

    all_tuples!(impl_plugin_tuples, 1, 15, P, M);
}

/// Builder for an ordered set of plugins. Adding a plugin type replaces its
/// earlier entry, so a group has at most one configured instance of each type.
#[derive(Default)]
pub struct PluginGroupBuilder {
    group_name: String,
    entries: Vec<Entry>,
}

struct Entry {
    id: TypeId,
    enabled: bool,
    install: Install,
}

impl PluginGroupBuilder {
    pub fn new() -> Self {
        Self {
            group_name: String::new(),
            entries: Vec::new(),
        }
    }

    pub fn start<G: PluginGroup>() -> Self {
        Self {
            group_name: G::name(),
            entries: Vec::new(),
        }
    }

    /// Name of the group that created this builder, used for diagnostics.
    pub fn name(&self) -> &str {
        &self.group_name
    }

    pub fn contains<P: Plugin>(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.id == TypeId::of::<P>())
    }

    pub fn enabled<P: Plugin>(&self) -> bool {
        self.entries
            .iter()
            .find(|entry| entry.id == TypeId::of::<P>())
            .is_some_and(|entry| entry.enabled)
    }

    pub fn add<P: Plugin>(mut self, plugin: P) -> Self {
        let id = TypeId::of::<P>();
        self.entries.retain(|existing| existing.id != id);
        let install: Install = Box::new(move |app| {
            app.add_plugin(plugin);
        });
        self.entries.push(Entry {
            id,
            enabled: true,
            install,
        });
        self
    }

    pub fn try_add<P: Plugin>(self, plugin: P) -> Result<Self, (Self, P)> {
        if self.contains::<P>() {
            Err((self, plugin))
        } else {
            Ok(self.add(plugin))
        }
    }

    pub fn disable<P: Plugin>(mut self) -> Self {
        let id = TypeId::of::<P>();
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == id)
            .expect("Cannot disable a plugin that does not exist in this group.");
        entry.enabled = false;
        self
    }

    pub fn enable<P: Plugin>(mut self) -> Self {
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == TypeId::of::<P>())
            .expect("Cannot enable a plugin that does not exist in this group.");
        entry.enabled = true;
        self
    }

    pub fn set<P: Plugin>(mut self, plugin: P) -> Self {
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == TypeId::of::<P>())
            .expect("Cannot set a plugin that does not exist in this group.");
        entry.install = Box::new(move |app| {
            app.add_plugin(plugin);
        });
        self
    }

    pub fn try_set<P: Plugin>(mut self, plugin: P) -> Result<Self, (Self, P)> {
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == TypeId::of::<P>())
        else {
            return Err((self, plugin));
        };
        entry.install = Box::new(move |app| {
            app.add_plugin(plugin);
        });
        Ok(self)
    }

    pub fn add_group<G: PluginGroup>(mut self, group: G) -> Self {
        let other = group.build();
        for entry in other.entries {
            self.entries.retain(|existing| existing.id != entry.id);
            self.entries.push(entry);
        }
        self
    }

    pub fn add_before<Target: Plugin, Insert: Plugin>(self, plugin: Insert) -> Self {
        self.try_add_before_overwrite::<Target, _>(plugin)
            .unwrap_or_else(|_| {
                panic!(
                    "Plugin does not exist in group: {}.",
                    core::any::type_name::<Target>()
                )
            })
    }

    pub fn add_after<Target: Plugin, Insert: Plugin>(self, plugin: Insert) -> Self {
        self.try_add_after_overwrite::<Target, _>(plugin)
            .unwrap_or_else(|_| {
                panic!(
                    "Plugin does not exist in group: {}.",
                    core::any::type_name::<Target>()
                )
            })
    }

    pub fn try_add_before<Target: Plugin, Insert: Plugin>(
        self,
        plugin: Insert,
    ) -> Result<Self, (Self, Insert)> {
        if self.contains::<Insert>() {
            return Err((self, plugin));
        }
        self.try_add_before_overwrite::<Target, _>(plugin)
    }

    pub fn try_add_after<Target: Plugin, Insert: Plugin>(
        self,
        plugin: Insert,
    ) -> Result<Self, (Self, Insert)> {
        if self.contains::<Insert>() {
            return Err((self, plugin));
        }
        self.try_add_after_overwrite::<Target, _>(plugin)
    }

    pub fn try_add_before_overwrite<Target: Plugin, Insert: Plugin>(
        mut self,
        plugin: Insert,
    ) -> Result<Self, (Self, Insert)> {
        let Some(target) = self
            .entries
            .iter()
            .position(|entry| entry.id == TypeId::of::<Target>())
        else {
            return Err((self, plugin));
        };
        self.insert_relative(target, plugin);
        Ok(self)
    }

    pub fn try_add_after_overwrite<Target: Plugin, Insert: Plugin>(
        mut self,
        plugin: Insert,
    ) -> Result<Self, (Self, Insert)> {
        let Some(target) = self
            .entries
            .iter()
            .position(|entry| entry.id == TypeId::of::<Target>())
        else {
            return Err((self, plugin));
        };
        self.insert_relative(target + 1, plugin);
        Ok(self)
    }

    fn insert_relative<P: Plugin>(&mut self, index: usize, plugin: P) {
        let id = TypeId::of::<P>();
        let old_index = self.entries.iter().position(|entry| entry.id == id);
        if let Some(old_index) = old_index {
            self.entries.remove(old_index);
        }
        let index = if old_index.is_some_and(|old| old < index) {
            index - 1
        } else {
            index
        };
        let install: Install = Box::new(move |app| {
            app.add_plugin(plugin);
        });
        self.entries.insert(
            index,
            Entry {
                id,
                enabled: true,
                install,
            },
        );
    }

    pub fn finish(self, app: &mut App) {
        for entry in self.entries {
            if entry.enabled {
                (entry.install)(app);
            }
        }
    }
}

impl PluginGroup for PluginGroupBuilder {
    fn build(self) -> PluginGroupBuilder {
        self
    }
}

/// Define a plugin group from default-constructible plugin types.
///
/// For plugins with runtime configuration, implement [`PluginGroup`] directly
/// and add the configured values in `build`.
#[macro_export]
macro_rules! plugin_group {
    {
        $(#[$group_meta:meta])*
        $vis:vis struct $group:ident {
            $(
                $(#[cfg(feature = $plugin_feature:literal)])?
                $(#[custom($plugin_meta:meta)])*
                $($plugin_path:ident::)* : $plugin_name:ident
            ),*
            $(
                $(,)?$(
                    #[plugin_group]
                    $(#[cfg(feature = $plugin_group_feature:literal)])?
                    $(#[custom($plugin_group_meta:meta)])*
                    $($plugin_group_path:ident::)* : $plugin_group_name:ident
                ),+
            )?
            $(
                $(,)?$(
                    #[doc(hidden)]
                    $(#[cfg(feature = $hidden_plugin_feature:literal)])?
                    $(#[custom($hidden_plugin_meta:meta)])*
                    $($hidden_plugin_path:ident::)* : $hidden_plugin_name:ident
                ),+
            )?
            $(
                $(,)? @fn {
                    $(
                        $(#[cfg(feature = $fn_plugin_feature:literal)])?
                        $(#[custom($fn_plugin_meta:meta)])*
                        $($fn_plugin_path:ident::)* : $fn_plugin_name:ident
                    ),*
                    $(
                        $(,)?$(
                            #[doc(hidden)]
                            $(#[cfg(feature = $fn_hidden_plugin_feature:literal)])?
                            $(#[custom($fn_hidden_plugin_meta:meta)])*
                            $($fn_hidden_plugin_path:ident::)* : $fn_hidden_plugin_name:ident
                        ),+
                    )?
                    $(,)?
                }
            )?

            $(,)?
        }
        $($(#[doc = $post_doc:literal])+)?
    } => {
        $(#[$group_meta])*
        ///
        $(#[doc = ::core::concat!(
            " - [`", ::core::stringify!($plugin_name), "`](" $(, ::core::stringify!($plugin_path), "::")*, ::core::stringify!($plugin_name), ")"
            $(, " - with feature `", $plugin_feature, "`")?
        )])*
       $($(#[doc = ::core::concat!(
            " - [`", ::core::stringify!($plugin_group_name), "`](" $(, ::core::stringify!($plugin_group_path), "::")*, ::core::stringify!($plugin_group_name), ")"
            $(, " - with feature `", $plugin_group_feature, "`")?
        )])+)?
        $($(#[doc = ::core::concat!(
            " - [`", ::core::stringify!($fn_plugin_name), "`](" $(, ::core::stringify!($fn_plugin_path), "::")*, ::core::stringify!($fn_plugin_name), ")"
            $(, " - with feature `", $fn_plugin_feature, "`")?
        )])*)?
        $(
            ///
            $(#[doc = $post_doc])+
        )?
        $vis struct $group;

        impl $crate::PluginGroup for $group {
            fn build(self) -> $crate::PluginGroupBuilder {
                let mut group = $crate::PluginGroupBuilder::start::<Self>();

                $(
                    $(#[cfg(feature = $plugin_feature)])?
                    $(#[$plugin_meta])*
                    {
                        const _: () = {
                            const fn check_default<T: ::core::default::Default>() {}
                            check_default::<$($plugin_path::)*$plugin_name>();
                        };

                        group = group.add(<$($plugin_path::)*$plugin_name>::default());
                    }
                )*
                $($(
                    $(#[cfg(feature = $plugin_group_feature)])?
                    $(#[$plugin_group_meta])*
                    {
                        const _: () = {
                            const fn check_default<T: ::core::default::Default>() {}
                            check_default::<$($plugin_group_path::)*$plugin_group_name>();
                        };

                        group = group.add_group(<$($plugin_group_path::)*$plugin_group_name>::default());
                    }
                )+)?
                $($(
                    $(#[cfg(feature = $hidden_plugin_feature)])?
                    $(#[$hidden_plugin_meta])*
                    {
                        const _: () = {
                            const fn check_default<T: ::core::default::Default>() {}
                            check_default::<$($hidden_plugin_path::)*$hidden_plugin_name>();
                        };

                        group = group.add(<$($hidden_plugin_path::)*$hidden_plugin_name>::default());
                    }
                )+)?
                $($(
                    $(#[cfg(feature = $fn_plugin_feature)])?
                    $(#[$fn_plugin_meta])*
                    {
                        group = group.add($($fn_plugin_path::)*$fn_plugin_name);
                    }
                )*)?
                $($($(
                    $(#[cfg(feature = $fn_hidden_plugin_feature)])?
                    $(#[$fn_hidden_plugin_meta])*
                    {
                        group = group.add($($fn_hidden_plugin_path::)*$fn_hidden_plugin_name);
                    }
                )+)?)?

                group
            }
        }
    };
}
