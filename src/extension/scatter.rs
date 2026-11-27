use crate::prelude::*;
use bevy_asset::Handle;
use bevy_ecs::prelude::*;
use bevy_pbr::*;
use std::borrow::Cow;

pub fn scatter_layer(name: impl Into<Cow<'static, str>>) -> impl Bundle
where
{
    (
        Name::new(name),
        ScatterLayerType::<ExtendedWindAffectedMaterial>::default(),
    )
}

impl ScatterMaterial for ExtendedWindAffectedMaterial {
    fn create_material(
        base: Option<StandardMaterial>,
        properties: &ScatterAssetProperties,
    ) -> ExtendedWindAffectedMaterial {
        ExtendedMaterial {
            base: base.unwrap_or_default(),
            extension: WindAffectedExtension::new(properties),
        }
    }

    fn update_material(
        material: &mut ExtendedWindAffectedMaterial,
        wind: WindOptions,
        options: ScatterMaterialOptions,
    ) {
        let ext = &mut material.extension;
        if ext.wind != wind || ext.options != options {
            ext.wind = wind;
            ext.options = options;
        }
    }

    fn component(material: Handle<ExtendedWindAffectedMaterial>) -> impl Component {
        MeshMaterial3d(material)
    }

    fn spawn(cmd: &mut Commands, request: SpawnRequest<ExtendedWindAffectedMaterial>) {
        request.spawn(cmd);
    }
}
