# Assets

Source files, as artists edit them. Games load the compressed versions that [`tools/process_assets`](../tools/process_assets/README.md) makes from them.

## scenes/reference

`reference.gltf` is a small scene for checking the renderer: a lantern on a post, a portable stereo, an avocado and a fish. It has 6 meshes, 4 materials and 14 textures of 1024 x 1024 pixels, including normal and metallic-roughness maps. It has no camera or light. It stands on the plane y = 0, about 2.7 units wide and 2.1 high.

All four models come from [Khronos glTF Sample Assets](https://github.com/KhronosGroup/glTF-Sample-Assets/tree/6927e3f720516e33929f0361d564a2c075f4b3d2) at commit `6927e3f`. Each is dedicated to the public domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode), which allows redistribution. The licenses were read on the linked pages on 23 December 2026. They exclude logos and associated trademarks, so the CC0 dedication does not cover any that appear on the models.

| Model | Author | Owner named by Khronos | License page |
| --- | --- | --- | --- |
| Lantern | sbtron, 2017 | Microsoft | [CC0 1.0](https://github.com/KhronosGroup/glTF-Sample-Assets/blob/6927e3f720516e33929f0361d564a2c075f4b3d2/Models/Lantern/LICENSE.md) |
| Boom Box | Microsoft, 2017 | Public | [CC0 1.0](https://github.com/KhronosGroup/glTF-Sample-Assets/blob/6927e3f720516e33929f0361d564a2c075f4b3d2/Models/BoomBox/LICENSE.md) |
| Avocado | Microsoft, 2017 | Public | [CC0 1.0](https://github.com/KhronosGroup/glTF-Sample-Assets/blob/6927e3f720516e33929f0361d564a2c075f4b3d2/Models/Avocado/LICENSE.md) |
| Barramundi Fish | Microsoft, 2017 | Public | [CC0 1.0](https://github.com/KhronosGroup/glTF-Sample-Assets/blob/6927e3f720516e33929f0361d564a2c075f4b3d2/Models/BarramundiFish/LICENSE.md) |

Changes made to the originals:

- Merged the four `.gltf` files and their buffers into one, with a parent node per model that sets its position, rotation and size.
- Halved the textures from 2048 x 2048. Colour was averaged in linear light, and normals were made unit length again.
- Removed the alpha channel of the Lantern and Barramundi Fish colour textures. Their materials are opaque, so it had no effect.
- Added one sampler with trilinear filtering, used by every texture.
- Added the `.meta` files that tell Bevy how to compress each texture.
