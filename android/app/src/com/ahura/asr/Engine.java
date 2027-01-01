package com.ahura.asr;

public final class Engine {
    static { System.loadLibrary("ahura_jni"); }
    private Engine() {}
    /** Loads the embedded models. Call off the UI thread, only when needed. */
    public static native void nativeWarmup();
    /** langMode: 0 auto, 1 Persian, 2 English. Samples: 16 kHz mono float. */
    private static native byte[] nativeTranscribeBytes(float[] samples, int langMode);
    public static String nativeTranscribe(float[] samples, int langMode) {
        byte[] b = nativeTranscribeBytes(samples, langMode);
        return b == null ? "" : new String(b, java.nio.charset.StandardCharsets.UTF_8);
    }
}
