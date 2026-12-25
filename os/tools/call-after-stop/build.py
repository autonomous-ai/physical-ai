import importlib.util, os, sys
os.chdir(os.path.join(sys.argv[1], "os/tools/brain-v3-acceptance")); sys.path.insert(0, ".")
spec = importlib.util.spec_from_file_location("r", "run-scene.py"); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
m.build(os.path.join(os.environ["CARGO_TARGET_DIR"], "release"))
