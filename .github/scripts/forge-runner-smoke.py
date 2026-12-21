"""Hearth Forge: one model's runner installed for real the way Get installs it (hearth-forge.py's own install_runner),
on a PC with no CUDA toolkit, then its modules imported (no graphics card needed for that). Run by
forge-runner-smoke.yml, one runner a job:

  forge-runner-smoke.py RUNNER            every prebuilt part from Hearth's release, nothing compiled; fails if it asks
                                          for nvcc or compiles anything
  forge-runner-smoke.py RUNNER --tools    the other way: no prebuilt wheels, Forge's own build tools (Get the build
                                          tools) compile every part

Writes ::error / ::notice annotations (the logs can't be read from outside)."""
import importlib.machinery
import importlib.util
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HELPER = os.path.join(ROOT, 'hosts/hearth-ui/apps/forge/helper/hearth-forge.py')

# What each runner's compiled parts and its own code are imported as: a compiled part that doesn't load is the failure
# this test is for; its own code may also need a file it gets at the first make (a warning, not a failure).
IMPORTS = {
    'hunyuan3d2': (['custom_rasterizer', 'custom_rasterizer_kernel'], ['hy3dgen.shapegen']),
    'triposr': (['torchmcubes'], ['tsr.system']),
    'sf3d': (['texture_baker', 'uv_unwrapper'], ['sf3d.system']),
    'hunyuan3d21': ([], ['hy3dshape']),
    'trellis2': (['nvdiffrast.torch', 'nvdiffrec_render', 'cumesh', 'flex_gemm', 'o_voxel'], ['trellis2']),
    'trellis': (['nvdiffrast.torch', 'diff_gaussian_rasterization', 'spconv.pytorch', 'xformers'], ['trellis']),
    'spar3d': (['texture_baker', 'uv_unwrapper'], ['spar3d.system']),
    'pixal3d': (['nvdiffrast.torch', 'nvdiffrec_render', 'cumesh', 'flex_gemm', 'o_voxel', 'natten'], []),
    'step1x3d': (['nvdiffrast.torch', 'pytorch3d', 'pytorch3d._C', 'custom_rasterizer', 'torch_cluster'], ['step1x3d_geometry']),
    'triposg': (['diso'], ['triposg']),
    'direct3ds2': (['torchsparse', 'udf_ext', 'flash_attn'], ['direct3d_s2']),
    'hi3dgen': (['spconv.pytorch'], ['hi3dgen']),
    'hi3d': (['flash_attn'], []),
    'ultrashape': (['diso', 'cubvh', 'flash_attn'], ['ultrashape']),
    'sam3dobjects': (['pytorch3d._C', 'gsplat', 'flash_attn', 'kaolin'], ['sam3d_objects']),
    'sam3dbody': (['detectron2._C'], ['sam_3d_body']),
    'triposplat': ([], []),
    'hyworld2': (['fused_ssim', 'spz', 'pytorch3d._C'], []),
    'lyra2': ([], []),
    'sharp': (['gsplat'], ['sharp']),
    'unirig': (['flash_attn', 'torch_cluster', 'torch_scatter', 'spconv.pytorch'], []),
    'puppeteer': (['pytorch3d._C', 'flash_attn', 'torch_scatter'], []),
}


# still compile a part on the PC (test_hearth_forge.py PrebuiltParts.STILL_BUILT_ON_THE_PC): their Get must offer the
# build tools before anything downloads
STILL_BUILT = {'lyra2', 'pixal3d'}


def note(kind, title, msg):
    print('::%s title=%s::%s' % (kind, title, str(msg).replace('\n', ' | ')[:900]), flush=True)


def main():
    rid = sys.argv[1]
    tools = '--tools' in sys.argv
    base = os.environ.setdefault('HEARTH_FORGE_DIR', '/tmp/forge')
    loader = importlib.machinery.SourceFileLoader('hearth_forge', HELPER)
    spec = importlib.util.spec_from_loader(loader.name, loader)
    h = importlib.util.module_from_spec(spec)
    loader.exec_module(h)
    cat = h.catalog()
    r = cat['runners'][rid]
    if tools:
        r.pop('wheels', None)
        r.pop('prebuilt', None)
        h.get_build_tools(lambda s: print('build tools:', s, flush=True))
        cc, ccv = h.nvcc()
        if not cc.startswith(h.build_tools_dir()) or not h.cxx().startswith(h.build_tools_dir()):
            note('error', rid, 'the build tools are there but not the ones used: nvcc %s, c++ %s' % (cc, h.cxx()))
            return 1
        note('notice', rid, 'build tools: nvcc %s at %s, c++ %s' % (ccv, cc, h.cxx()))
    else:
        if h.nvcc()[0]:
            note('error', rid, 'this runner has nvcc (%s): the test is for a PC without one' % h.nvcc()[0])
            return 1
        if rid in STILL_BUILT:
            try:
                h.runner_preflight(rid, cat)
                note('error', rid, '%s still compiles parts, but Get didn\'t offer the build tools' % r['name'])
                return 1
            except h.Fail as e:
                ok = e.fix == {'kind': 'buildTools'}
                note('notice' if ok else 'error', rid, 'without the build tools: %s (fix %s)' % (e, e.fix))
                return 0 if ok else 1
    asked = []
    real = h.cmd

    last = {}

    def watch(args, *a, **k):
        a0 = list(args)
        if a0 and a0[0].endswith('nvcc'):
            asked.append(a0)
        if '--no-build-isolation' in a0 and not tools:
            asked.append(a0)
        code, out = real(args, *a, **k)
        if code != 0 and 'install' in a0:
            last['out'] = out
        return code, out
    h.cmd = watch
    try:
        h.install_runner(rid, cat, lambda s: print('step:', s, flush=True))
    except h.Fail as e:
        note('error', rid, 'Get stopped: %s (fix %s)' % (e, e.fix))
        out = last.get('out', '')
        why = [l for l in out.splitlines() if any(w in l for w in ('ERROR', 'error:', 'conflict', 'requires', 'depends on', 'Cannot install', 'because'))]
        note('error', rid + ' pip', ' | '.join(why[-14:])[-2500:] or out[-2500:])
        return 1
    if not tools:
        nv = [a for a in asked if a and a[0].endswith('nvcc')]
        if nv:
            note('error', rid, 'it asked for nvcc: %s' % nv[:2])
            return 1
        built = [a[-1] for a in asked if '--no-build-isolation' in a and ('./' in a[-1] or 'git+' in a[-1])]
        if built:
            note('warning', rid, 'built on the PC (no CUDA, it worked): %s' % built)
    ready = json.load(open(os.path.join(h.runner_dir(rid), 'ready.json')))
    py = h.runner_python(rid)
    src = h.runner_src(rid, r)
    paths = [src] + [os.path.join(src, p) for p in r.get('path') or []]
    env = dict(os.environ, PYTHONPATH=os.pathsep.join(paths))
    env.update({k: str(v) for k, v in (r.get('env') or {}).items()})
    parts, own = IMPORTS.get(rid, ([], []))
    bad = 0
    for mod in parts + own:
        p = subprocess.run([py, '-c', 'import torch, %s; print(getattr(%s, "__file__", ""))' % (mod, mod)], capture_output=True, text=True, env=env, cwd=src, timeout=900)
        if p.returncode == 0:
            note('notice', '%s %s' % (rid, mod), 'loads: ' + p.stdout.strip()[-200:])
            continue
        why = (p.stderr.strip().splitlines() or ['?'])[-1]
        if any(x in p.stderr for x in ('libcuda.so', 'no NVIDIA driver', 'Found no NVIDIA driver', 'active drivers', 'CUDA driver', 'No CUDA GPUs')):
            note('notice', '%s %s' % (rid, mod), 'loads up to NVIDIA\'s driver, which this runner hasn\'t: ' + why)
        elif mod in parts:
            note('error', '%s %s' % (rid, mod), why + ' || ' + p.stderr[-700:])
            bad += 1
        else:
            note('warning', '%s %s' % (rid, mod), why)
    note('notice', rid, 'installed: torch %s, built %s, missing %s' % (ready.get('torch'), ready.get('built'), ready.get('missing')))
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
