package com.ahura.asr;

import android.Manifest;
import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.net.Uri;
import android.widget.Toast;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Gravity;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

public class MainActivity extends Activity {
    @Override protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        LinearLayout root = new LinearLayout(this);
        android.widget.ScrollView scroll = new android.widget.ScrollView(this);
        scroll.addView(root);
        scroll.setBackgroundColor(AhuraIme.EGYPTIAN);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setGravity(Gravity.CENTER_HORIZONTAL);
        root.setPadding(64, 96, 64, 64);
        root.setBackgroundColor(AhuraIme.EGYPTIAN);

        TextView title = new TextView(this);
        title.setText("Ahura ASR");
        title.setTextColor(Color.WHITE);
        title.setTextSize(30);
        title.setGravity(Gravity.CENTER);
        root.addView(title);

        TextView body = new TextView(this);
        body.setText("کیبورد صوتی فارسی و انگلیسی، کاملاً آفلاین.\n\n"
                + "۱. اجازهٔ میکروفون را بدهید.\n"
                + "۲. کیبورد Ahura ASR را در تنظیمات فعال کنید.\n"
                + "۳. هرجا خواستید کیبورد را به Ahura سوییچ کنید، دکمهٔ میکروفون را نگه دارید و صحبت کنید.\n\n"
                + "تا وقتی این کیبورد انتخاب نشده، برنامه هیچ مصرف باتری یا حافظه‌ای ندارد.");
        body.setTextColor(0xFFDCEBF5);
        body.setTextSize(16);
        body.setPadding(0, 48, 0, 48);
        root.addView(body);

        Button mic = button("اجازهٔ میکروفون");
        mic.setOnClickListener(v -> requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, 1));
        root.addView(mic);

        Button enable = button("فعال‌کردن کیبورد در تنظیمات");
        enable.setOnClickListener(v -> startActivity(new Intent(Settings.ACTION_INPUT_METHOD_SETTINGS)));
        root.addView(enable);

        Button pick = button("انتخاب کیبورد Ahura");
        pick.setOnClickListener(v -> {
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            if (imm != null) imm.showInputMethodPicker();
        });
        root.addView(pick);

        TextView about = new TextView(this);
        about.setText("\nدربارهٔ Ahura ASR\nساخته‌شده توسط Ahura\n"
                + "گیت‌هاب: github.com/ahuraaD/Ahura-ASR\n"
                + "تلگرام: t.me/AhuraWork\n"
                + "حمایت با سولانا:\n8Q27HUUFzQvcpLuYdssQYp594xsTTzr4u7qKFeUjeH5V");
        about.setTextColor(0xFFDCEBF5);
        about.setTextSize(14);
        about.setPadding(0, 32, 0, 16);
        root.addView(about);

        Button github = button("صفحهٔ گیت‌هاب پروژه");
        github.setOnClickListener(v -> openUrl("https://github.com/ahuraaD/Ahura-ASR"));
        root.addView(github);

        Button telegram = button("ارتباط در تلگرام");
        telegram.setOnClickListener(v -> openUrl("https://t.me/AhuraWork"));
        root.addView(telegram);

        Button copyWallet = button("کپی آدرس سولانا");
        copyWallet.setOnClickListener(v -> {
            ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText("Solana",
                        "8Q27HUUFzQvcpLuYdssQYp594xsTTzr4u7qKFeUjeH5V"));
                Toast.makeText(this, "آدرس سولانا کپی شد", Toast.LENGTH_SHORT).show();
            }
        });
        root.addView(copyWallet);

        setContentView(scroll);
        if (getIntent() != null && getIntent().getBooleanExtra("ask_mic", false)
                && checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, 1);
        }
    }

    private void openUrl(String url) {
        startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
    }

    private Button button(String text) {
        Button b = new Button(this);
        b.setText(text);
        b.setTextSize(16);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, 12, 0, 12);
        b.setLayoutParams(lp);
        return b;
    }
}
