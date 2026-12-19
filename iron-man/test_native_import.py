"""Synthetic importer integration, without private resource data."""
import json
from pathlib import Path
import struct
import tempfile
import unittest

from native_import import build_resource, load_parts, split_part
from native_resource import inspect_template
from native_readback import readback
from test_native_resource import fixture


def part():
    return dict(name='synthetic', primitive=0, material=None,
                positions=[(0,0,0),(1,2,3),(4,5,6),(7,8,9)],
                normals=[(0,0,1)]*4, uvs=[(10,-20)]*4,
                joints=[(560,300,0,0)]*4, weights=[(.5,.5,0,0)]*4,
                triangles=[(0,1,2),(2,1,3),(3,0,1)])


def glb(path, mutate=lambda d: None):
    binary = bytearray()
    doc = dict(asset={'version':'2.0'}, scene=0, scenes=[{'nodes':[0,1]}],
               nodes=[{'name':'SKEL_ROOT'}, {'name':'mesh','mesh':0,'skin':0}],
               skins=[{'joints':[0]}], meshes=[{'primitives':[{'attributes':{}}]}],
               accessors=[],bufferViews=[],buffers=[])
    def accessor(rows, fmt, kind, component):
        binary.extend(bytes(-len(binary)%4))
        start = len(binary)
        for row in rows:
            binary.extend(struct.pack(fmt,*row))
        doc['bufferViews'].append(dict(buffer=0,byteOffset=start,byteLength=len(binary)-start))
        doc['accessors'].append(dict(bufferView=len(doc['bufferViews'])-1,count=len(rows),type=kind,componentType=component))
        return len(doc['accessors'])-1
    primitive = doc['meshes'][0]['primitives'][0]
    for name,rows,fmt,kind,component in [
            ('POSITION',[(0,0,0),(1,2,3),(0,1,0)],'<3f','VEC3',5126),
            ('NORMAL',[(0,1,0)]*3,'<3f','VEC3',5126),
            ('TEXCOORD_0',[(0,0)]*3,'<2f','VEC2',5126),
            ('JOINTS_0',[(0,0,0,0)]*3,'<4H','VEC4',5123),
            ('WEIGHTS_0',[(1,0,0,0)]*3,'<4f','VEC4',5126)]:
        primitive['attributes'][name] = accessor(rows,fmt,kind,component)
    primitive['indices'] = accessor([(0,),(1,),(2,)],'<H','SCALAR',5123)
    doc['skins'][0]['inverseBindMatrices'] = accessor([tuple(float(i==j) for j in range(4) for i in range(4))],'<16f','MAT4',5126)
    doc['buffers'] = [{'byteLength':len(binary)}]
    mutate(doc)
    encoded = json.dumps(doc).encode()
    encoded += b' '*(-len(encoded)%4)
    binary.extend(bytes(-len(binary)%4))
    body = struct.pack('<I4s',len(encoded),b'JSON')+encoded+struct.pack('<I4s',len(binary),b'BIN\0')+binary
    path.write_bytes(struct.pack('<4sII',b'glTF',2,12+len(body))+body)


def reader_fixture():
    """A structurally populated 300-bone resource for the pinned Rust reader."""
    resource = fixture()
    skeleton = inspect_template(resource)['skeleton']
    for at, size in ((0x478, 8), (0x668, 8), (0x700, 32), (0x720, 32),
                     (skeleton+0x28, 16), (skeleton+0x6c, 2)):
        resource.allow_patch(at, size)
    for buffer, descriptor in ((0x450,0x700),(0x640,0x720)):
        struct.pack_into('<Q',resource.virtual,buffer+0x28,0x50000000+descriptor)
        resource.virtual[descriptor:descriptor+32] = bytes(32)
    bones = bytearray(300*0x50)
    inverse = bytearray()
    for i in range(300):
        offset = i*0x50
        name = 'SKEL_ROOT' if i == 0 else 'B%03d' % i
        name_pointer = resource.append_virtual(name.encode()+b'\0')
        struct.pack_into('<4f',bones,offset,0,0,0,1)
        struct.pack_into('<3fI',bones,offset+0x10,0,0,0,i)
        struct.pack_into('<3f',bones,offset+0x20,1,1,1)
        struct.pack_into('<Q',bones,offset+0x30,name_pointer)
        struct.pack_into('<IhhHHHH',bones,offset+0x40,0,-1,-1 if i==0 else 0,i,i,i,300 if i==0 else i+1)
        inverse.extend(struct.pack('<16f',*(float(r==c) for c in range(4) for r in range(4))))
    bone_pointer = resource.append_virtual(bones)
    inverse_pointer = resource.append_virtual(inverse)
    struct.pack_into('<QQ',resource.virtual,skeleton+0x28,bone_pointer,inverse_pointer)
    struct.pack_into('<H',resource.virtual,skeleton+0x6c,300)
    geometry = part()
    for key in ('positions','normals','uvs','joints','weights'):
        geometry[key] = geometry[key][:3]
    geometry['joints'] = [(299,0,0,0)]*3
    geometry['triangles'] = [(0,1,2)]
    build_resource(resource,inspect_template(resource),[geometry])
    return resource


class ImportTests(unittest.TestCase):
    def test_partition_limits_descriptor_fields(self):
        original = part()
        original['triangles'] = [(0,1,2)]*44000
        chunks = split_part(original)
        self.assertEqual(sum(len(p['triangles']) for p in chunks),44000)
        self.assertTrue(all(len(p['triangles']) <= 43690 for p in chunks))

    def test_reader_fixture(self):
        resource = reader_fixture()
        resource.serialize()
        actual = readback(resource,bone_count=300)
        self.assertEqual((actual['vertex_count'],actual['triangle_count']), (3,1))
        self.assertEqual(actual['geometries'][0]['joints'][0],(299,0,0,0))

    def test_partition_attributes_and_order(self):
        original = part()
        parts = split_part(original,3)
        recovered = []
        for chunk in parts:
            for face in chunk['triangles']:
                recovered.append(tuple(original['positions'].index(chunk['positions'][i]) for i in face))
            for i,p in enumerate(chunk['positions']):
                old = original['positions'].index(p)
                for attr in ('normals','uvs','joints','weights'):
                    self.assertEqual(chunk[attr][i],original[attr][old])
        self.assertEqual(recovered,original['triangles'])

    def test_build_and_independent_readback(self):
        resource = fixture()
        for buffer,descriptor in ((0x450,0x700),(0x640,0x720)):
            struct.pack_into('<Q',resource.virtual,buffer+0x28,0x50000000+descriptor)
            resource.virtual[descriptor:descriptor+32] = bytes(range(32))
        skeleton = inspect_template(resource)['skeleton']
        struct.pack_into('<H',resource.virtual,skeleton+0x6c,600)
        original = bytes(resource.virtual)
        build_resource(resource,inspect_template(resource),split_part(part(),3))
        actual = readback(resource,bone_count=600)
        self.assertEqual(actual['triangle_count'],3)
        self.assertEqual(actual['geometries'][0]['joints'][0],(560,300,0,0))
        self.assertEqual(resource.virtual[skeleton:skeleton+0x70],original[skeleton:skeleton+0x70])
        self.assertEqual(resource.virtual[:0x40],original[:0x40])
        self.assertEqual(resource.physical[:128],bytes(range(128)))

    def test_load_glb_and_rejections(self):
        rig = dict(bone_count=1,bones=[dict(name='SKEL_ROOT',index=0,parent=-1)])
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/'synthetic.glb'
            glb(path)
            parts,_,_ = load_parts(path,rig)
            self.assertEqual(parts[0]['positions'][1],(1,-3,2))
            self.assertEqual(parts[0]['normals'][0],(0,0,1))
            self.assertEqual(parts[0]['joints'][0],(0,0,0,0))
            mutations = [
                lambda d: d['nodes'][1].update(translation=[1,0,0]),
                lambda d: d['nodes'][0].update(translation=[1,0,0]),
                lambda d: d['skins'][0].update(inverseBindMatrices=0),
                lambda d: d['meshes'][0]['primitives'][0].update(targets=[{}]),
                lambda d: d['meshes'][0]['primitives'][0]['attributes'].update(COLOR_0=0)]
            for mutation in mutations:
                glb(path,mutation)
                with self.assertRaises(ValueError):
                    load_parts(path,rig)


if __name__ == '__main__':
    import sys
    if len(sys.argv) == 3 and sys.argv[1] == '--write-reader-fixture':
        Path(sys.argv[2]).write_bytes(reader_fixture().serialize())
    else:
        unittest.main()
