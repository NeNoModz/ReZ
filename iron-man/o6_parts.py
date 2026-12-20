"""Build offline part-local streams, without copying donor models into a pack."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
from tempfile import TemporaryDirectory

from game_rig import load_rig
from native_import import build_resource, compare_readback, load_parts, require
from native_readback import readback
from native_resource import Resource, inspect_template


def split_materials(parts, materials):
    groups = [[] for _ in materials]
    for p in parts:
        i = p['material']
        require(type(i) is int and 0 <= i < len(groups), 'Unassigned material')
        groups[i].append(p)
    require(groups and all(groups), 'Expected a mesh for every material')
    return groups


def store(path, data):
    with path.open('xb') as f:
        f.write(data)
    digest = hashlib.sha256(data).hexdigest()
    require(hashlib.sha256(path.read_bytes()).hexdigest() == digest, 'Readback mismatch')
    return dict(file=path.name, bytes=len(data), sha256=digest)


def stage(glb, template, output):
    require(not output.exists(), 'Choose a new staging directory')
    rig = load_rig(template)
    parts, materials, digest = load_parts(glb, rig)
    groups = split_materials(parts, materials)
    report = dict(source_glb_sha256=digest, installable=False, bone_count=rig['bone_count'],
                  parts=[], template_sha256=hashlib.sha256(template.read_bytes()).hexdigest())
    output.parent.mkdir(exist_ok=True, parents=True)
    with TemporaryDirectory(dir=output.parent) as tmp:
        folder = Path(tmp)/'stage'
        folder.mkdir()
        for i, group in enumerate(groups):
            r = Resource.read(template)
            summaries = build_resource(r, inspect_template(r), group, rig, 'donor-packed')
            # Reopen serialized bytes rather than inspecting the encoder's in-memory tables.
            temp = Path(tmp)/'study.zft'
            temp.write_bytes(r.serialize())
            r = Resource.read(temp)
            actual = readback(r, rig['bone_count'])
            errors = compare_readback(group, actual, 'donor-packed')
            info = inspect_template(r)
            model = info['model']
            n = r.u16(model+0x14)
            offset = r.readv(model+0x28, 4*n, 4)
            palette = struct.unpack_from(f'<{n}I', r.virtual, offset)
            item = dict(index=i, material=materials[i]['name'], palette=list(palette),
                        vertices=actual['vertex_count'], triangles=actual['triangle_count'],
                        errors=errors, geometries=[])
            for k, geo in enumerate(info['geometries']):
                name = f'm{i:02d}_g{k:02d}'
                entry = dict(meshlets=summaries[k]['meshlets'], source=group[k]['name'])
                for slot in ('vertex','meshlet'):
                    start, size = geo[slot+'_data'], geo[slot+'_bytes']
                    entry[slot] = store(folder/(name+'.'+slot), r.physical[start:start+size])
                off = geo['decl']
                entry['declaration'] = store(folder/(name+'.decl'), r.virtual[off:off+0x13c])
                item['geometries'].append(entry)
            report['parts'].append(item)
            print(item['material'], item['vertices'], item['triangles'], n, flush=True)
        require(sum(p['triangles'] for p in report['parts']) == sum(len(p['triangles']) for p in parts),
                'Triangle loss')
        (folder/'geometry.json').write_text(json.dumps(report, indent=2),encoding='utf8')
        folder.rename(output)
    return report


def link_materials(geometry, textures):
    """Match by source identity AND index. Never guess native shader assignments."""
    require(geometry['source_glb_sha256'] == textures['source_glb_sha256'], 'Different source assets')
    materials = textures['materials']
    by_index = {m['index']: m for m in materials}
    require(len(by_index) == len(materials) == len(geometry['parts']) > 0, 'Bad material table')
    links = []
    for part in geometry['parts']:
        m = by_index.pop(part['index'], None)
        require(m is not None and m['name'] == part['material'], 'Wrong material identity')
        links.append(dict(index=part['index'], name=m['name'], albedo=m['roles']['albedo']['file'],
                          geometry_count=len(part['geometries']), triangles=part['triangles']))
    return dict(installable=False, source_glb_sha256=geometry['source_glb_sha256'], bindings=links)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('glb', 'template', 'output'):
        parser.add_argument(name, type=Path)
    parser.add_argument('--textures', type=Path, help='Directory from o6_textures.py')
    args = parser.parse_args()
    geometry = stage(args.glb, args.template, args.output)
    if args.textures:
        from o6_textures import validate
        textures = json.loads((args.textures/'texture-manifest.json').read_text(encoding='utf8'))
        links = link_materials(geometry, textures)
        validate(args.textures, textures)
        (args.output/'bindings.json').write_text(json.dumps(links, indent=2), encoding='utf8')
