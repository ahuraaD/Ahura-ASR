package com.ahura.asr;

import android.Manifest;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.RectF;
import android.inputmethodservice.InputMethodService;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.view.MotionEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

import java.util.ArrayList;
import java.util.List;

/**
 * Minimal voice keyboard. Nothing runs until this keyboard is selected and
 * the mic is pressed: no background service, no network, models load lazily.
 */
public class AhuraIme extends InputMethodService {
    static final int EGYPTIAN = 0xFF03203D;
    static final int STONE = 0xFF639CC5;
    static final int GOLD = 0xFFD9A05E;
    static final int RED = 0xFFE5484D;

    private KeyboardView view;
    private volatile boolean recording;
    private volatile boolean transcribing;
    private boolean latched;
    private long downAt;
    private Thread recordThread;
    private final List<Short> samples = new ArrayList<>();
    private volatile String partial = "";
    private volatile float level;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private SharedPreferences prefs;

    int langMode() { return prefs.getInt("lang", 0); }

    @Override public void onCreate() {
        super.onCreate();
        prefs = getSharedPreferences("ahura", MODE_PRIVATE);
    }

    @Override public View onCreateInputView() {
        view = new KeyboardView();
        return view;
    }

    @Override public void onFinishInputView(boolean finishingInput) {
        stopRecording(false);
        super.onFinishInputView(finishingInput);
    }

    @Override public void onDestroy() {
        stopRecording(false);
        super.onDestroy();
    }

    private boolean hasMicPermission() {
        return checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED;
    }

    private void requestMicPermission() {
        Intent i = new Intent(this, MainActivity.class);
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        i.putExtra("ask_mic", true);
        startActivity(i);
    }

    synchronized void startRecording() {
        if (recording || transcribing) return;
        if (!hasMicPermission()) { requestMicPermission(); return; }
        recording = true;
        partial = "";
        synchronized (samples) { samples.clear(); }
        recordThread = new Thread(this::recordLoop, "ahura-record");
        recordThread.start();
        new Thread(this::partialLoop, "ahura-partial").start();
        refresh();
    }

    private void recordLoop() {
        int rate = 16000;
        int min = AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
        AudioRecord rec = null;
        try {
            rec = new AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, rate,
                    AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, Math.max(min, rate));
            if (rec.getState() != AudioRecord.STATE_INITIALIZED) return;
            rec.startRecording();
            short[] buf = new short[1600];
            while (recording) {
                int n = rec.read(buf, 0, buf.length);
                if (n <= 0) continue;
                float peak = 0;
                synchronized (samples) {
                    for (int i = 0; i < n; i++) {
                        samples.add(buf[i]);
                        float a = Math.abs(buf[i]) / 32768f;
                        if (a > peak) peak = a;
                    }
                }
                level = peak;
                ui.post(this::refresh);
            }
        } catch (SecurityException ignored) {
        } finally {
            if (rec != null) {
                try { rec.stop(); } catch (Exception ignored) {}
                rec.release();
            }
        }
    }

    private float[] snapshot(int maxSeconds) {
        synchronized (samples) {
            int max = maxSeconds * 16000;
            int start = Math.max(0, samples.size() - max);
            float[] out = new float[samples.size() - start];
            for (int i = start; i < samples.size(); i++) out[i - start] = samples.get(i) / 32768f;
            return out;
        }
    }

    private void partialLoop() {
        Engine.nativeWarmup();
        while (recording) {
            try { Thread.sleep(1100); } catch (InterruptedException e) { return; }
            if (!recording) break;
            float[] pcm = snapshot(25);
            if (pcm.length < 16000) continue;
            String text = Engine.nativeTranscribe(pcm, langMode());
            if (recording && text != null && !text.isEmpty()) {
                partial = text;
                ui.post(this::refresh);
            }
        }
    }

    synchronized void stopRecording(boolean commit) {
        if (!recording) return;
        recording = false;
        latched = false;
        level = 0;
        if (!commit) { partial = ""; refresh(); return; }
        transcribing = true;
        refresh();
        new Thread(() -> {
            float[] pcm = snapshot(180);
            String text = pcm.length > 4000 ? Engine.nativeTranscribe(pcm, langMode()) : "";
            ui.post(() -> {
                transcribing = false;
                partial = "";
                if (text != null && !text.trim().isEmpty()) {
                    InputConnection ic = getCurrentInputConnection();
                    if (ic != null) ic.commitText(text.trim() + " ", 1);
                }
                refresh();
            });
        }, "ahura-final").start();
    }

    private void refresh() { if (view != null) view.invalidate(); }

    private void deleteWord() {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        CharSequence before = ic.getTextBeforeCursor(64, 0);
        if (before == null || before.length() == 0) return;
        int i = before.length();
        while (i > 0 && Character.isWhitespace(before.charAt(i - 1))) i--;
        while (i > 0 && !Character.isWhitespace(before.charAt(i - 1))) i--;
        ic.deleteSurroundingText(before.length() - i, 0);
    }

    private void pressEnter() {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        EditorInfo ei = getCurrentInputEditorInfo();
        int action = ei != null ? ei.imeOptions & EditorInfo.IME_MASK_ACTION : 0;
        if (action != 0 && action != EditorInfo.IME_ACTION_NONE) ic.performEditorAction(action);
        else ic.commitText("\n", 1);
    }

    private void switchKeyboard() {
        InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (imm != null) imm.showInputMethodPicker();
    }

    private final class KeyboardView extends View {
        private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final float[] bars = new float[28];

        KeyboardView() { super(AhuraIme.this); }

        private float dp(float v) { return v * getResources().getDisplayMetrics().density; }

        @Override protected void onMeasure(int wSpec, int hSpec) {
            setMeasuredDimension(MeasureSpec.getSize(wSpec), (int) dp(248));
        }

        @Override protected void onDraw(Canvas c) {
            int w = getWidth(), h = getHeight();
            c.drawColor(EGYPTIAN);
            // status / partial text
            p.setTextAlign(Paint.Align.CENTER);
            p.setColor(0xFFDCEBF5);
            p.setTextSize(dp(15));
            String status;
            if (!hasMicPermission()) status = "برای شروع، اجازهٔ میکروفون را بدهید";
            else if (transcribing) status = "در حال تبدیل…";
            else if (recording) status = partial.isEmpty() ? "گوش می‌دهم…" : tail(partial, 90);
            else status = "نگه دارید و صحبت کنید";
            c.drawText(status, w / 2f, dp(34), p);
            // waveform
            float midY = dp(78);
            float barW = dp(5), gap = dp(4);
            float total = bars.length * (barW + gap);
            float x = (w - total) / 2f;
            for (int i = 0; i < bars.length; i++) {
                float target = recording ? Math.min(1f, level * (0.5f + 0.5f * (float) Math.sin(i * 1.7 + System.currentTimeMillis() / 90.0))) : 0.06f;
                bars[i] += (target - bars[i]) * 0.4f;
                float bh = dp(4) + bars[i] * dp(34);
                p.setColor(recording ? STONE : 0xFF2A4A66);
                c.drawRoundRect(new RectF(x, midY - bh / 2, x + barW, midY + bh / 2), dp(3), dp(3), p);
                x += barW + gap;
            }
            if (recording) postInvalidateDelayed(60);
            // mic button
            float cx = w / 2f, cy = dp(158), r = dp(42);
            p.setStyle(Paint.Style.STROKE);
            p.setStrokeWidth(dp(2));
            p.setColor(GOLD);
            c.drawCircle(cx, cy, r + dp(6) + (recording ? dp(3) * (float) Math.abs(Math.sin(System.currentTimeMillis() / 300.0)) : 0), p);
            p.setStyle(Paint.Style.FILL);
            p.setColor(recording ? RED : STONE);
            c.drawCircle(cx, cy, r, p);
            drawMic(c, cx, cy);
            // bottom row buttons
            String[] labels = {langLabel(), "حذف کلمه", "Enter ⏎", "کیبورد ⌨"};
            float bw = w / 4f;
            p.setTextSize(dp(14));
            for (int i = 0; i < 4; i++) {
                float bx = i * bw;
                p.setColor(0xFF0A2E4A);
                c.drawRoundRect(new RectF(bx + dp(6), h - dp(46), bx + bw - dp(6), h - dp(8)), dp(10), dp(10), p);
                p.setColor(0xFFDCEBF5);
                c.drawText(labels[i], bx + bw / 2f, h - dp(22), p);
            }
        }

        private String langLabel() {
            switch (langMode()) {
                case 1: return "فارسی";
                case 2: return "English";
                default: return "خودکار ✨";
            }
        }

        private String tail(String s, int max) {
            return s.length() <= max ? s : "…" + s.substring(s.length() - max);
        }

        private void drawMic(Canvas c, float cx, float cy) {
            p.setColor(Color.WHITE);
            float mw = dp(13), mh = dp(24);
            c.drawRoundRect(new RectF(cx - mw / 2, cy - mh / 2 - dp(4), cx + mw / 2, cy + mh / 2 - dp(4)), mw / 2, mw / 2, p);
            p.setStyle(Paint.Style.STROKE);
            p.setStrokeWidth(dp(3));
            RectF arc = new RectF(cx - dp(13), cy - dp(12), cx + dp(13), cy + dp(14));
            c.drawArc(arc, 0, 180, false, p);
            c.drawLine(cx, cy + dp(14), cx, cy + dp(20), p);
            p.setStyle(Paint.Style.FILL);
        }

        @Override public boolean onTouchEvent(MotionEvent e) {
            int w = getWidth(), h = getHeight();
            float x = e.getX(), y = e.getY();
            if (e.getAction() == MotionEvent.ACTION_DOWN) {
                if (y > h - dp(52)) {
                    int i = Math.min(3, Math.max(0, (int) (x / (w / 4f))));
                    if (i == 0) prefs.edit().putInt("lang", (langMode() + 1) % 3).apply();
                    else if (i == 1) deleteWord();
                    else if (i == 2) pressEnter();
                    else switchKeyboard();
                    invalidate();
                    return true;
                }
                float dx = x - w / 2f, dy = y - dp(158);
                if (dx * dx + dy * dy < dp(56) * dp(56)) {
                    if (recording && latched) { stopRecording(true); return true; }
                    downAt = System.currentTimeMillis();
                    startRecording();
                    return true;
                }
            } else if (e.getAction() == MotionEvent.ACTION_UP || e.getAction() == MotionEvent.ACTION_CANCEL) {
                if (recording && !latched) {
                    if (System.currentTimeMillis() - downAt < 400) latched = true; // tap = latch
                    else stopRecording(true);
                    invalidate();
                    return true;
                }
            }
            return super.onTouchEvent(e);
        }
    }
}
