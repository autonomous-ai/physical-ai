# Reachy Mini model for Physical AI

This distribution contains the MJCF, 49 referenced meshes and kinematics
data from [Pollen Robotics’ Reachy Mini 1.16.0](https://pypi.org/project/reachy-mini/1.16.0/).
It has no Python dependencies. Install the SDK with
`python -m pip install "physical-ai-sdk[reachy]"` for simulation.

See [NOTICE](NOTICE) for attribution and the upstream Creative Commons
BY-SA-NC hardware design note. [LICENSE](LICENSE) reproduces the original
software licence.

## Build from this checkout

Use Python 3.11 or later with pip and build installed.

```sh
python prepare.py
python -m build
```

For offline preparation pass the path of the unmodified upstream wheel to
`prepare.py`. The script checks its SHA-256 and licence before extracting
the model. Both wheel and sdist builds verify the complete data inventory.
The generated source directory stays out of Git.

After building, run `python verify.py /path/to/reachy_mini-1.16.0-py3-none-any.whl` to compare both artifacts with the original wheel.
