# Synthetic FL Studio plugin database

A fake `Plugin database` folder that copies FL Studio's layout, for tests and demos. The `.fst` files are not real presets. Regenerate with:

    cargo run -p ctrlroom-cli -- synth testdata/synthetic-plugin-database

The automated tests build fresh copies in temporary folders, so this sample is never changed by them.
