# .github/workflows

| File | What it's for |
| --- | --- |
| `build.yml` | On every pull request: formatting, lints and tests, then both programs and the guide, kept as `cascade-engine-windows`, and the platformer sample exported and started, kept as `sample-game`. On every merge into main, also the installer, published as release `build-<number>`, which installed copies update to by themselves. The ten newest are kept. |
