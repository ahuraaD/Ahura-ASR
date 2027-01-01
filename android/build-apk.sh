#!/bin/bash
set -e
export JAVA_HOME=~/jdk17 PATH=~/jdk17/bin:$PATH
BT=~/android-sdk/build-tools/34.0.0
AJAR=~/android-sdk/platforms/android-34/android.jar
cd "$(dirname "$0")"
rm -rf build && mkdir -p build/classes build/apk/lib/arm64-v8a
cp jni/target/aarch64-linux-android/release/libahura_jni.so build/apk/lib/arm64-v8a/
$BT/aapt2 compile --dir app/res -o build/res.zip
$BT/aapt2 link -o build/apk/base.apk -I $AJAR --manifest app/AndroidManifest.xml build/res.zip --min-sdk-version 26 --target-sdk-version 34
~/jdk17/bin/javac -encoding UTF-8 -source 17 -target 17 -cp $AJAR -d build/classes $(find app/src -name '*.java')
$BT/d8 --lib $AJAR --output build/apk $(find build/classes -name '*.class')
cd build/apk && unzip -q -o base.apk -x base.apk && rm base.apk
# store .so uncompressed for direct mmap loading
zip -q -0 ../unsigned.apk resources.arsc
zip -q -r ../unsigned.apk . -x resources.arsc
cd ../..
$BT/zipalign -f 4 build/unsigned.apk build/aligned.apk
if [ ! -f ahura.keystore ]; then
  ~/jdk17/bin/keytool -genkeypair -keystore ahura.keystore -alias ahura -keyalg RSA -keysize 2048 -validity 10000 -storepass ahuraasr -keypass ahuraasr -dname "CN=Ahura, O=AhuraWork" > /dev/null 2>&1
fi
$BT/apksigner sign --ks ahura.keystore --ks-pass pass:ahuraasr --key-pass pass:ahuraasr --out AhuraASR-android-v1.0.0.apk build/aligned.apk
$BT/apksigner verify AhuraASR-android-v1.0.0.apk && ls -lh AhuraASR-android-v1.0.0.apk
