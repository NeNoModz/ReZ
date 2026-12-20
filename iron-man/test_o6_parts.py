import unittest
from o6_parts import link_materials, split_materials


class Staging(unittest.TestCase):
    def test_order_and_identity(self):
        parts = [{'index': n, 'material': str(n), 'geometries': [{}], 'triangles': 2} for n in (0, 1)]
        mats = [{'index': n, 'name': str(n), 'roles': {'albedo': {'file': str(n)}}} for n in (1, 0)]
        geo = dict(source_glb_sha256='abc', parts=parts)
        tex = dict(source_glb_sha256='abc', materials=mats)
        self.assertEqual([v['albedo'] for v in link_materials(geo, tex)['bindings']], ['0', '1'])
        with self.assertRaises(ValueError):
            link_materials(geo, dict(tex, source_glb_sha256='def'))
        mats[0]['index'] = 0
        with self.assertRaises(ValueError):
            link_materials(geo, tex)

    def test_missing_or_unassigned(self):
        for index in (None, 1, -1, True):
            with self.assertRaises(ValueError):
                split_materials([dict(material=index)], [{}])
        with self.assertRaises(ValueError):
            split_materials([dict(material=0)], [{}, {}])
