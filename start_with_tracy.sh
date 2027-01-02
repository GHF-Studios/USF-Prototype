cd /tmp/USF-Prototype-deep-scale
export PATH=/mnt/storage_alpha/Vapor/tools/rustup/home/toolchains/1.101.0-x86_64-unknown-linux-gnu/bin:$PATH
export CARGO_HOME=/mnt/storage_alpha/Vapor/tools/cargo/home
export CARGO_TARGET_DIR=/mnt/storage_alpha/Vapor/target/usf-prototype
./cargo.sh run -p usf-runtime-workbench --features profiling-tracy