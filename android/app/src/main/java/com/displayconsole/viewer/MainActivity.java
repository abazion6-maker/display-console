package com.displayconsole.viewer;

import android.animation.ObjectAnimator;
import android.animation.PropertyValuesHolder;
import android.animation.ValueAnimator;
import android.app.Activity;
import android.app.UiModeManager;
import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Display Viewer for Android: discovers HKM DISPLAY CONSOLE hosts on the local
 * network or connects to a typed address, authenticates with the optional
 * 16-character access code, and renders streamed desktop frames.
 */
public class MainActivity extends Activity implements ViewerClient.Listener {

    // HKM Cobalt & Midnight Slate Blue brand palette
    private static final int BG_MAIN = Color.parseColor("#09111F");
    private static final int BG_CARD = Color.parseColor("#0D192D");
    private static final int BG_CARD_SOFT = Color.parseColor("#0B1526");
    private static final int BORDER_SOFT = Color.parseColor("#1C3154");
    private static final int ACCENT = Color.parseColor("#2563EB");
    private static final int ACCENT_BRIGHT = Color.parseColor("#38BDF8");
    private static final int TEXT_PRIMARY = Color.parseColor("#E8F0FE");
    private static final int TEXT_TITLE = Color.parseColor("#BFDBFE");
    private static final int TEXT_SECONDARY = Color.parseColor("#9AADC9");
    private static final int TEXT_MUTED = Color.parseColor("#647694");
    private static final int WARN = Color.parseColor("#F59E0B");
    private static final int ERROR = Color.parseColor("#F87171");
    private static final int FAIL_FILL = Color.parseColor("#34141A");
    private static final int BUSY_FILL = Color.parseColor("#2A2210");

    private static final int STATE_IDLE = 0;
    private static final int STATE_BUSY = 1;
    private static final int STATE_STREAMING = 2;
    private static final int STATE_FAILED = 3;

    private View headerBar;
    private View statusDot;
    private TextView headerStatus;
    private ScrollView connectPanel;
    private TextView statusBanner;
    private Button scanButton;
    private Button checkUpdateButton;
    private ProgressBar scanProgress;
    private TextView scanLabel;
    private LinearLayout updateBar;
    private TextView updateLabel;
    private Button installUpdateButton;
    private ProgressBar updateProgress;
    private EditText addressInput;
    private LinearLayout consolesContainer;
    private TextView emptyConsoles;
    private TextView selectedConsole;
    private EditText passwordInput;
    private Button connectButton;
    private Button disconnectButton;
    private FrameLayout streamPanel;
    private ImageView streamImage;
    private LinearLayout streamWaiting;
    private LinearLayout streamOverlay;
    private TextView streamStatus;
    private TextView streamStats;
    private Button streamProfileButton;
    private Button streamAudioButton;
    private Button streamDisconnectButton;

    private ObjectAnimator pulseAnimator;
    private boolean isTvDevice;

    private final ExecutorService networkPool = Executors.newFixedThreadPool(2);
    private final ExecutorService decodePool = Executors.newSingleThreadExecutor();
    private final Handler uiHandler = new Handler(Looper.getMainLooper());
    private static final long STREAM_OVERLAY_HIDE_DELAY_MS = 4500L;
    private final Runnable hideStreamOverlay = new Runnable() {
        @Override public void run() {
            if (streaming && streamOverlay != null && streamOverlay.getVisibility() == View.VISIBLE) {
                hideOverlayAnimated();
            }
        }
    };

    private final List<ViewerClient.ConsoleInfo> consoles = new ArrayList<>();
    private ViewerClient.ConsoleInfo selected;
    private ViewerClient client;
    private UdpAudioPlayer audioPlayer;
    private boolean audioEnabled = false;
    private boolean audioActiveOnHost;
    private boolean binaryModeActive;
    private boolean sessionEncrypted;
    private String sessionSas = "";
    private String latencyProfile = "ultra_low";
    private ViewerClient.UpdateInfo pendingUpdate;
    private boolean updateChecking;
    private boolean updateDownloading;
    private boolean scanning;
    private volatile boolean streaming;

    private final Object frameLock = new Object();
    private byte[] pendingJpeg;
    private long pendingSeq;
    private double pendingRttMs;
    private boolean decodeRunning;
    private final AtomicLong framesReceived = new AtomicLong();
    private final AtomicLong bytesReceived = new AtomicLong();
    private int sessionFps = 60;
    private long lastUiStatsAt;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().setStatusBarColor(Color.parseColor("#0F2752"));
        getWindow().setNavigationBarColor(BG_MAIN);
        setContentView(R.layout.activity_main);

        headerBar = findViewById(R.id.headerBar);
        statusDot = findViewById(R.id.statusDot);
        UiModeManager uiMode = (UiModeManager) getSystemService(Context.UI_MODE_SERVICE);
        isTvDevice = uiMode != null && uiMode.getCurrentModeType() == Configuration.UI_MODE_TYPE_TELEVISION;
        headerStatus = findViewById(R.id.headerStatus);
        connectPanel = findViewById(R.id.connectPanel);
        statusBanner = findViewById(R.id.statusBanner);
        scanButton = findViewById(R.id.scanButton);
        checkUpdateButton = findViewById(R.id.checkUpdateButton);
        scanProgress = findViewById(R.id.scanProgress);
        scanLabel = findViewById(R.id.scanLabel);
        updateBar = findViewById(R.id.updateBar);
        updateLabel = findViewById(R.id.updateLabel);
        installUpdateButton = findViewById(R.id.installUpdateButton);
        updateProgress = findViewById(R.id.updateProgress);
        addressInput = findViewById(R.id.addressInput);
        consolesContainer = findViewById(R.id.consolesContainer);
        emptyConsoles = findViewById(R.id.emptyConsoles);
        selectedConsole = findViewById(R.id.selectedConsole);
        passwordInput = findViewById(R.id.passwordInput);
        connectButton = findViewById(R.id.connectButton);
        disconnectButton = findViewById(R.id.disconnectButton);
        streamPanel = findViewById(R.id.streamPanel);
        streamImage = findViewById(R.id.streamImage);
        streamWaiting = findViewById(R.id.streamWaiting);
        streamOverlay = findViewById(R.id.streamOverlay);
        streamStatus = findViewById(R.id.streamStatus);
        streamStats = findViewById(R.id.streamStats);
        streamProfileButton = findViewById(R.id.streamProfileButton);
        streamAudioButton = findViewById(R.id.streamAudioButton);
        streamDisconnectButton = findViewById(R.id.streamDisconnectButton);

        setHeaderPill(TEXT_MUTED, "Idle", false);
        setBanner(STATE_IDLE, "Ready. Scan for HKM DISPLAY CONSOLE hosts on your LAN.");

        scanButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { scanConsoles(); }
        });
        checkUpdateButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { checkForAppUpdate(true); }
        });
        installUpdateButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { downloadAndInstallUpdate(); }
        });
        streamProfileButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { cycleLatencyProfile(); }
        });
        streamAudioButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { toggleAudio(); }
        });
        findViewById(R.id.useAddressButton).setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { useManualAddress(); }
        });
        connectButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { connect(); }
        });
        disconnectButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { disconnect(true); }
        });
        streamDisconnectButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { disconnect(true); }
        });
        addressInput.setOnEditorActionListener(new TextView.OnEditorActionListener() {
            @Override public boolean onEditorAction(TextView v, int actionId, KeyEvent event) {
                if (actionId == EditorInfo.IME_ACTION_DONE) {
                    useManualAddress();
                    return true;
                }
                return false;
            }
        });
        passwordInput.setOnEditorActionListener(new TextView.OnEditorActionListener() {
            @Override public boolean onEditorAction(TextView v, int actionId, KeyEvent event) {
                if (actionId == EditorInfo.IME_ACTION_DONE) {
                    connect();
                    return true;
                }
                return false;
            }
        });
        streamImage.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                toggleOverlayAnimated();
            }
        });

        if (isTvDevice) {
            scanButton.requestFocus();
        }
        scanConsoles();
        checkForAppUpdate(false);
    }

    @Override
    protected void onDestroy() {
        uiHandler.removeCallbacks(hideStreamOverlay);
        stopPulse();
        if (audioPlayer != null) {
            audioPlayer.stop();
            audioPlayer = null;
        }
        if (client != null) client.stop();
        networkPool.shutdownNow();
        decodePool.shutdownNow();
        super.onDestroy();
    }

    @Override
    public void onBackPressed() {
        if (streaming || streamPanel.getVisibility() == View.VISIBLE) {
            disconnect(true);
            return;
        }
        super.onBackPressed();
    }

    @Override
    public void onUserInteraction() {
        super.onUserInteraction();
        if (streaming && streamOverlay != null && streamOverlay.getVisibility() == View.VISIBLE) {
            scheduleOverlayAutoHide();
        }
    }

    @Override
    public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (streaming || streamPanel.getVisibility() == View.VISIBLE) {
            if (keyCode == KeyEvent.KEYCODE_MENU || keyCode == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE) {
                toggleOverlayAnimated();
                return true;
            }
            if ((keyCode == KeyEvent.KEYCODE_DPAD_CENTER || keyCode == KeyEvent.KEYCODE_ENTER)
                    && !streamDisconnectButton.hasFocus()
                    && !streamProfileButton.hasFocus()
                    && !streamAudioButton.hasFocus()) {
                toggleOverlayAnimated();
                return true;
            }
        }
        return super.onKeyDown(keyCode, event);
    }

    private void setFullscreenImmersive(boolean enabled) {
        if (Build.VERSION.SDK_INT >= 19) {
            int flags = enabled
                    ? (View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY)
                    : View.SYSTEM_UI_FLAG_VISIBLE;
            getWindow().getDecorView().setSystemUiVisibility(flags);
        }
    }

    private void toggleOverlayAnimated() {
        if (streamOverlay.getVisibility() == View.VISIBLE) {
            hideOverlayAnimated();
        } else {
            uiHandler.removeCallbacks(hideStreamOverlay);
            streamOverlay.animate().cancel();
            streamOverlay.setAlpha(0f);
            streamOverlay.setVisibility(View.VISIBLE);
            streamOverlay.animate().alpha(1f).setDuration(180).start();
            streamDisconnectButton.requestFocus();
            scheduleOverlayAutoHide();
        }
    }

    private void hideOverlayAnimated() {
        uiHandler.removeCallbacks(hideStreamOverlay);
        streamOverlay.animate().cancel();
        streamOverlay.animate().alpha(0f).setDuration(180).withEndAction(new Runnable() {
            @Override public void run() {
                streamOverlay.setVisibility(View.GONE);
                streamOverlay.setAlpha(1f);
                if (isTvDevice && streaming) streamImage.requestFocus();
            }
        }).start();
    }

    private void scheduleOverlayAutoHide() {
        uiHandler.removeCallbacks(hideStreamOverlay);
        uiHandler.postDelayed(hideStreamOverlay, STREAM_OVERLAY_HIDE_DELAY_MS);
    }

    private void startPulse() {
        if (pulseAnimator != null) return;
        pulseAnimator = ObjectAnimator.ofPropertyValuesHolder(
                statusDot,
                PropertyValuesHolder.ofFloat(View.SCALE_X, 1.0f, 1.45f, 1.0f),
                PropertyValuesHolder.ofFloat(View.SCALE_Y, 1.0f, 1.45f, 1.0f),
                PropertyValuesHolder.ofFloat(View.ALPHA, 1.0f, 0.5f, 1.0f));
        pulseAnimator.setDuration(1100);
        pulseAnimator.setRepeatCount(ValueAnimator.INFINITE);
        pulseAnimator.start();
    }

    private void stopPulse() {
        if (pulseAnimator != null) {
            pulseAnimator.cancel();
            pulseAnimator = null;
        }
        statusDot.setScaleX(1.0f);
        statusDot.setScaleY(1.0f);
        statusDot.setAlpha(1.0f);
    }

    private GradientDrawable rounded(int fill, int strokeColor, int strokeDp, float radiusDp) {
        GradientDrawable g = new GradientDrawable();
        float d = getResources().getDisplayMetrics().density;
        g.setColor(fill);
        g.setCornerRadius(radiusDp * d);
        if (strokeDp > 0) g.setStroke(Math.max(1, (int) (strokeDp * d)), strokeColor);
        return g;
    }

    private int dp(float value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private void setBanner(int state, String text) {
        statusBanner.setText(text);
        if (state == STATE_FAILED) {
            statusBanner.setTextColor(ERROR);
            statusBanner.setBackground(rounded(FAIL_FILL, ERROR, 1, 9));
        } else if (state == STATE_BUSY) {
            statusBanner.setTextColor(TEXT_PRIMARY);
            statusBanner.setBackground(rounded(BUSY_FILL, WARN, 1, 9));
        } else if (state == STATE_STREAMING) {
            statusBanner.setTextColor(TEXT_PRIMARY);
            statusBanner.setBackground(rounded(BG_CARD_SOFT, ACCENT_BRIGHT, 1, 9));
        } else {
            statusBanner.setTextColor(TEXT_SECONDARY);
            statusBanner.setBackground(rounded(BG_CARD_SOFT, BORDER_SOFT, 1, 9));
        }
    }

    private void setHeaderPill(int color, String text, boolean pulse) {
        headerStatus.setText(text);
        int r = Color.red(color), g = Color.green(color), b = Color.blue(color);
        int fill = Color.argb(36, r, g, b);
        GradientDrawable pill = new GradientDrawable();
        pill.setColor(fill);
        pill.setCornerRadius(dp(14));
        pill.setStroke(Math.max(1, dp(1)), color);
        findViewById(R.id.statusPill).setBackground(pill);
        GradientDrawable dot = new GradientDrawable();
        dot.setShape(GradientDrawable.OVAL);
        dot.setColor(color);
        statusDot.setBackground(dot);
        if (pulse) startPulse();
        else stopPulse();
    }

    private void setScanningUi(boolean busy) {
        scanProgress.setVisibility(busy ? View.VISIBLE : View.GONE);
        scanLabel.setVisibility(busy ? View.VISIBLE : View.GONE);
        scanButton.setEnabled(!busy);
    }

    private void scanConsoles() {
        if (scanning) return;
        scanning = true;
        setScanningUi(true);
        setBanner(STATE_BUSY, "Scanning the local network for HKM DISPLAY CONSOLE...");
        networkPool.execute(new Runnable() {
            @Override public void run() {
                final List<ViewerClient.ConsoleInfo> found = ViewerClient.discover(ViewerClient.DISCOVERY_PORT, 1600);
                runOnUiThread(new Runnable() {
                    @Override public void run() {
                        scanning = false;
                        setScanningUi(false);
                        mergeConsoles(found, false);
                        if (found.isEmpty()) {
                            setBanner(STATE_IDLE, "No consoles found. Ensure HKM DISPLAY CONSOLE is running with Sharing ON.");
                        } else {
                            setBanner(STATE_IDLE, "Found " + found.size() + " console(s).");
                        }
                    }
                });
            }
        });
    }

    private void mergeConsoles(List<ViewerClient.ConsoleInfo> found, boolean selectFirst) {
        boolean changed = false;
        for (ViewerClient.ConsoleInfo c : found) {
            boolean exists = false;
            for (int i = 0; i < consoles.size(); i++) {
                ViewerClient.ConsoleInfo old = consoles.get(i);
                if (old.ip.equals(c.ip) && old.port == c.port) {
                    consoles.set(i, c);
                    exists = true;
                    changed = true;
                    break;
                }
            }
            if (!exists) {
                consoles.add(c);
                changed = true;
            }
        }
        if (selectFirst && selected == null && !consoles.isEmpty()) {
            selected = consoles.get(0);
            updateSelectedLabel();
        }
        if (changed) renderConsoles();
    }

    private void renderConsoles() {
        consolesContainer.removeAllViews();
        emptyConsoles.setVisibility(consoles.isEmpty() ? View.VISIBLE : View.GONE);
        float d = getResources().getDisplayMetrics().density;
        for (final ViewerClient.ConsoleInfo c : consoles) {
            boolean isSelected = selected != null && selected.ip.equals(c.ip) && selected.port == c.port;

            LinearLayout row = new LinearLayout(this);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(android.view.Gravity.CENTER_VERTICAL);
            row.setBackground(rounded(BG_CARD_SOFT, isSelected ? ACCENT_BRIGHT : BORDER_SOFT, 1, 9));
            row.setPadding((int) (11 * d), (int) (9 * d), (int) (9 * d), (int) (9 * d));
            LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            rowLp.bottomMargin = (int) (7 * d);
            row.setLayoutParams(rowLp);

            View dot = new View(this);
            GradientDrawable dotBg = new GradientDrawable();
            dotBg.setShape(GradientDrawable.OVAL);
            dotBg.setColor(isSelected ? ACCENT_BRIGHT : TEXT_MUTED);
            dot.setBackground(dotBg);
            LinearLayout.LayoutParams dotLp = new LinearLayout.LayoutParams((int) (10 * d), (int) (10 * d));
            dotLp.rightMargin = (int) (9 * d);
            row.addView(dot, dotLp);

            LinearLayout texts = new LinearLayout(this);
            texts.setOrientation(LinearLayout.VERTICAL);
            LinearLayout.LayoutParams textsLp = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
            row.addView(texts, textsLp);

            TextView name = new TextView(this);
            name.setText(c.label());
            name.setTextColor(TEXT_TITLE);
            name.setTextSize(14f);
            name.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
            texts.addView(name);

            TextView detail = new TextView(this);
            detail.setText(c.detail());
            detail.setTextColor(TEXT_SECONDARY);
            detail.setTextSize(11.5f);
            texts.addView(detail);

            Button select = new Button(this);
            select.setText("Select");
            select.setAllCaps(false);
            select.setTextSize(12f);
            select.setTextColor(TEXT_PRIMARY);
            select.setTypeface(android.graphics.Typeface.create("sans-serif-medium", android.graphics.Typeface.NORMAL));
            select.setBackgroundResource(R.drawable.btn_action);
            if (Build.VERSION.SDK_INT >= 21) select.setBackgroundTintList(null);
            select.setStateListAnimator(null);
            select.setPadding(dp(12), 0, dp(12), 0);
            select.setMinHeight(dp(34));
            select.setMinimumHeight(dp(34));
            select.setLayoutParams(new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, dp(34)));
            select.setFocusable(true);
            select.setOnFocusChangeListener(new View.OnFocusChangeListener() {
                @Override public void onFocusChange(View v, boolean hasFocus) {
                    int strokeColor = hasFocus ? ACCENT_BRIGHT : (isSelected ? ACCENT_BRIGHT : BORDER_SOFT);
                    row.setBackground(rounded(hasFocus ? Color.parseColor("#112547") : BG_CARD_SOFT, strokeColor, hasFocus ? 2 : 1, 9));
                }
            });
            select.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    selected = c;
                    updateSelectedLabel();
                    renderConsoles();
                    setBanner(STATE_IDLE, "Using " + c.ip + ":" + c.port + ". Tap or press Connect to link.");
                    if (isTvDevice) connectButton.requestFocus();
                }
            });
            row.addView(select);

            consolesContainer.addView(row);
        }
    }

    private void updateSelectedLabel() {
        if (selected == null) {
            selectedConsole.setText("Select a console from the list above to connect.");
            selectedConsole.setTextColor(TEXT_MUTED);
        } else {
            selectedConsole.setText("Console: " + selected.name + " (" + selected.ip + ":" + selected.port + ")");
            selectedConsole.setTextColor(TEXT_PRIMARY);
        }
    }

    private void useManualAddress() {
        final String text = addressInput.getText().toString().trim();
        hideKeyboard();
        if (text.isEmpty()) {
            setBanner(STATE_FAILED, "Type the Console address (for example 192.168.1.20 or its PC name) first.");
            return;
        }
        setBanner(STATE_BUSY, "Looking up " + text + "...");
        networkPool.execute(new Runnable() {
            @Override public void run() {
                try {
                    final ViewerClient.ConsoleInfo info = ViewerClient.fromManualAddress(text, ViewerClient.TCP_PORT);
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            List<ViewerClient.ConsoleInfo> one = new ArrayList<>();
                            one.add(info);
                            selected = info;
                            mergeConsoles(one, true);
                            selected = info;
                            updateSelectedLabel();
                            renderConsoles();
                            setBanner(STATE_IDLE, "Using " + info.ip + ":" + info.port + ". Tap Connect to link to " + text + ".");
                        }
                    });
                } catch (final Exception e) {
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            setBanner(STATE_FAILED, "Could not find \"" + text + "\". Check the address shown on HKM DISPLAY CONSOLE -> Connect Viewer.");
                        }
                    });
                }
            }
        });
    }

    private String profileLabel(String code) {
        if ("balanced".equals(code)) return "Balanced HD";
        if ("sharp".equals(code)) return "Sharp Native";
        return "Ultra-Low";
    }

    private void cycleLatencyProfile() {
        if ("ultra_low".equals(latencyProfile)) latencyProfile = "balanced";
        else if ("balanced".equals(latencyProfile)) latencyProfile = "sharp";
        else latencyProfile = "ultra_low";
        streamProfileButton.setText(profileLabel(latencyProfile));
        if (client != null) client.sendLatencyProfile(latencyProfile);
    }

    private void toggleAudio() {
        audioEnabled = !audioEnabled;
        if (audioPlayer != null) audioPlayer.setMuted(!audioEnabled);
        streamAudioButton.setText(audioEnabled ? (audioActiveOnHost ? "Audio: ON" : "Audio: Wait") : "Audio: Mute");
        if (client != null) client.sendAudioToggle(audioEnabled);
    }

    private void checkForAppUpdate(final boolean userInitiated) {
        if (updateChecking || updateDownloading) return;
        updateChecking = true;
        checkUpdateButton.setEnabled(false);
        checkUpdateButton.setText("Checking...");
        networkPool.execute(new Runnable() {
            @Override public void run() {
                try {
                    final ViewerClient.UpdateInfo info = ViewerClient.checkForUpdate(
                            ViewerClient.DEFAULT_UPDATE_URL, ViewerClient.VERSION);
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            updateChecking = false;
                            checkUpdateButton.setEnabled(true);
                            checkUpdateButton.setText("Check updates");
                            if (info != null) {
                                pendingUpdate = info;
                                updateBar.setVisibility(View.VISIBLE);
                                updateLabel.setText("Update v" + info.version + " ready (auto-download & install)");
                                installUpdateButton.setText("Update v" + info.version);
                                installUpdateButton.setEnabled(true);
                                updateProgress.setVisibility(View.GONE);
                                if (userInitiated) {
                                    setBanner(STATE_IDLE, "HKM Display Viewer v" + info.version + " is available.");
                                }
                            } else {
                                pendingUpdate = null;
                                updateBar.setVisibility(View.GONE);
                                if (userInitiated) {
                                    setBanner(STATE_IDLE, "HKM Display Viewer v" + ViewerClient.VERSION + " is up to date.");
                                }
                            }
                        }
                    });
                } catch (final Exception e) {
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            updateChecking = false;
                            checkUpdateButton.setEnabled(true);
                            checkUpdateButton.setText("Check updates");
                            if (userInitiated) {
                                setBanner(STATE_FAILED, "Update check failed: " + e.getMessage());
                            }
                        }
                    });
                }
            }
        });
    }

    private void downloadAndInstallUpdate() {
        if (updateDownloading || pendingUpdate == null) return;
        if (Build.VERSION.SDK_INT >= 26 && !getPackageManager().canRequestPackageInstalls()) {
            try {
                Intent perm = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                        Uri.parse("package:" + getPackageName()));
                startActivity(perm);
                setBanner(STATE_BUSY, "Allow 'Install unknown apps' for HKM Display Viewer, then press Update again.");
            } catch (Exception e) {
                setBanner(STATE_FAILED, "Enable unknown-app installs in Settings, then press Update again.");
            }
            return;
        }
        final ViewerClient.UpdateInfo info = pendingUpdate;
        updateDownloading = true;
        installUpdateButton.setEnabled(false);
        updateProgress.setVisibility(View.VISIBLE);
        updateProgress.setProgress(0);
        updateLabel.setText("Downloading v" + info.version + "...");
        final File dir = new File(getCacheDir(), "updates");
        final String fileName = "HKM-DisplayViewer-" + info.version + ".apk";
        final File dest = new File(dir, fileName);

        networkPool.execute(new Runnable() {
            @Override public void run() {
                try {
                    ViewerClient.downloadApk(info.apkUrl, dest, info.apkSha256, new ViewerClient.DownloadProgress() {
                        @Override public void onProgress(final long downloaded, final long total) {
                            runOnUiThread(new Runnable() {
                                @Override public void run() {
                                    if (total > 0) {
                                        int pct = (int) Math.min(100, (downloaded * 100L) / total);
                                        updateProgress.setProgress(pct);
                                        updateLabel.setText("Downloading v" + info.version + " (" + pct + "%)");
                                    } else {
                                        updateLabel.setText(String.format(Locale.US, "Downloading v%s (%.1f MB)",
                                                info.version, downloaded / 1048576.0));
                                    }
                                }
                            });
                        }
                    });
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            updateDownloading = false;
                            installUpdateButton.setEnabled(true);
                            updateProgress.setProgress(100);
                            updateLabel.setText("Launching installer for v" + info.version + "...");
                            try {
                                Uri apkUri = UpdateFileProvider.uriFor(fileName);
                                Intent install = new Intent(Intent.ACTION_VIEW);
                                install.setDataAndType(apkUri, "application/vnd.android.package-archive");
                                install.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
                                startActivity(install);
                            } catch (Exception e) {
                                setBanner(STATE_FAILED, "Could not launch installer: " + e.getMessage());
                            }
                        }
                    });
                } catch (final Exception e) {
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            updateDownloading = false;
                            installUpdateButton.setEnabled(true);
                            updateProgress.setVisibility(View.GONE);
                            updateLabel.setText("Download failed — tap Update to retry");
                            setBanner(STATE_FAILED, "Update download failed: " + e.getMessage());
                        }
                    });
                }
            }
        });
    }

    private void connect() {
        if (client != null) {
            client.stop();
            client = null;
        }
        if (audioPlayer != null) {
            audioPlayer.stop();
            audioPlayer = null;
        }
        if (selected == null) {
            setBanner(STATE_FAILED, "Select a console first, or type its address in Console address and tap Use address.");
            return;
        }
        hideKeyboard();
        final ViewerClient.ConsoleInfo target = selected;
        final String password = passwordInput.getText().toString();
        framesReceived.set(0);
        bytesReceived.set(0);
        synchronized (frameLock) {
            pendingJpeg = null;
            pendingSeq = 0;
            pendingRttMs = 0.0;
            decodeRunning = false;
        }
        sessionFps = 60;
        lastUiStatsAt = 0;
        streaming = true;
        audioActiveOnHost = false;
        binaryModeActive = false;
        audioPlayer = new UdpAudioPlayer();
        int audioPort = audioPlayer.start(!audioEnabled);
        setHeaderPill(WARN, "Connecting...", true);
        setBanner(STATE_BUSY, "Connecting to " + target.name + " (" + target.ip + ")...");
        final String deviceName = (Build.MANUFACTURER + " " + Build.MODEL).trim();
        ViewerClient c = new ViewerClient();
        client = c;
        c.start(target.ip, target.port, password, deviceName, audioPort, this);
    }

    private void disconnect(boolean userInitiated) {
        if (audioPlayer != null) {
            audioPlayer.stop();
            audioPlayer = null;
        }
        if (client != null) {
            client.stop();
            client = null;
        }
        streaming = false;
        uiHandler.removeCallbacks(hideStreamOverlay);
        getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        setFullscreenImmersive(false);
        synchronized (frameLock) {
            pendingJpeg = null;
            decodeRunning = false;
        }
        streamImage.setImageBitmap(null);
        streamPanel.setVisibility(View.GONE);
        headerBar.setVisibility(View.VISIBLE);
        connectPanel.setVisibility(View.VISIBLE);
        if (isTvDevice) connectButton.requestFocus();
        setHeaderPill(TEXT_MUTED, "Idle", false);
        if (userInitiated) {
            setBanner(STATE_IDLE, "Disconnected.");
        }
    }

    private void showStreamPanel() {
        connectPanel.setVisibility(View.GONE);
        headerBar.setVisibility(View.GONE);
        setFullscreenImmersive(true);
        streamPanel.setAlpha(0f);
        streamPanel.setVisibility(View.VISIBLE);
        streamPanel.animate().alpha(1f).setDuration(220).start();
        streamWaiting.setVisibility(View.VISIBLE);
        streamOverlay.setVisibility(View.VISIBLE);
        streamProfileButton.setText(profileLabel(latencyProfile));
        streamAudioButton.setText(audioEnabled ? (audioActiveOnHost ? "Audio: ON" : "Audio: Wait") : "Audio: Mute");
        streamStatus.setText("Connected \u00B7 waiting for frames");
        streamStats.setText("0 frames \u00B7 0.0 MB \u00B7 0 ms");
        streamDisconnectButton.requestFocus();
        scheduleOverlayAutoHide();
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    }

    private void hideKeyboard() {
        View v = getCurrentFocus();
        if (v != null) {
            InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) imm.hideSoftInputFromWindow(v.getWindowToken(), 0);
        }
    }

    @Override
    public void onStage(String stage, String message) {
        final String msg = message;
        runOnUiThread(new Runnable() {
            @Override public void run() {
                if (!streaming) return;
                setHeaderPill(WARN, "Connecting...", true);
                setBanner(STATE_BUSY, msg);
            }
        });
    }

    @Override
    public void onSession(final int fps, final boolean binaryMode, final boolean audioOn,
                          int audioRate, int audioChannels, final String profile,
                          final boolean encrypted, final String sas, final HkmCrypto.AudioCipher audioCipher) {
        if (audioPlayer != null && audioCipher != null) {
            audioPlayer.setCipher(audioCipher);
        }
        runOnUiThread(new Runnable() {
            @Override public void run() {
                sessionFps = fps > 0 ? fps : 30;
                binaryModeActive = binaryMode;
                audioActiveOnHost = audioOn;
                sessionEncrypted = encrypted;
                if (sas != null && !sas.isEmpty()) sessionSas = sas;
                if (profile != null && !profile.isEmpty()) latencyProfile = profile;
                streamProfileButton.setText(profileLabel(latencyProfile));
                streamAudioButton.setText(audioEnabled ? (audioActiveOnHost ? "Audio: ON" : "Audio: Wait") : "Audio: Mute");
            }
        });
    }

    @Override
    public void onFrame(byte[] jpeg, long seq, int fps, long frames, long bytes, double rttMs) {
        sessionFps = fps > 0 ? fps : 30;
        framesReceived.set(frames);
        bytesReceived.set(bytes);
        boolean startDecode = false;
        synchronized (frameLock) {
            pendingJpeg = jpeg;
            pendingSeq = seq;
            pendingRttMs = rttMs;
            if (!decodeRunning) {
                decodeRunning = true;
                startDecode = true;
            }
        }
        if (startDecode) {
            decodePool.execute(new Runnable() {
                @Override public void run() { decodeLoop(); }
            });
        }
    }

    private void decodeLoop() {
        BitmapFactory.Options opts = new BitmapFactory.Options();
        opts.inPreferredConfig = Bitmap.Config.RGB_565;
        opts.inDither = false;
        while (true) {
            byte[] data;
            double rttMs;
            synchronized (frameLock) {
                if (pendingJpeg == null || !streaming) {
                    decodeRunning = false;
                    return;
                }
                data = pendingJpeg;
                pendingJpeg = null;
                rttMs = pendingRttMs;
            }
            Bitmap bmp = BitmapFactory.decodeByteArray(data, 0, data.length, opts);
            if (bmp != null) {
                final Bitmap frameBmp = bmp;
                final double frameRtt = rttMs;
                runOnUiThread(new Runnable() {
                    @Override public void run() { applyFrame(frameBmp, frameRtt); }
                });
            }
        }
    }

    private void applyFrame(Bitmap bmp, double rttMs) {
        if (!streaming) return;
        if (streamPanel.getVisibility() != View.VISIBLE) showStreamPanel();
        streamImage.setImageBitmap(bmp);
        streamImage.setVisibility(View.VISIBLE);
        streamWaiting.setVisibility(View.GONE);
        setHeaderPill(ACCENT_BRIGHT, "Streaming", true);
        long now = System.currentTimeMillis();
        if (now - lastUiStatsAt >= 150 || lastUiStatsAt == 0) {
            lastUiStatsAt = now;
            long frames = framesReceived.get();
            long bytes = bytesReceived.get();
            double mb = bytes / 1048576.0;
            String modeTag = sessionEncrypted ? ("E2EE " + sessionSas) : (binaryModeActive ? "BIN" : "JSON");
            String status = "Streaming \u00B7 " + modeTag + " \u00B7 up to " + sessionFps + " fps";
            streamStatus.setText(status);
            streamStats.setText(String.format(Locale.US, "%d frames \u00B7 %.1f MB \u00B7 %.0f ms", frames, mb, rttMs));
            setBanner(STATE_STREAMING, status);
        }
    }

    @Override
    public void onError(final String message) {
        runOnUiThread(new Runnable() {
            @Override public void run() {
                if (audioPlayer != null) {
                    audioPlayer.stop();
                    audioPlayer = null;
                }
                if (client == null && !streaming) return;
                boolean wasStreaming = streaming;
                streaming = false;
                client = null;
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                setFullscreenImmersive(false);
                if (wasStreaming) {
                    streamPanel.setVisibility(View.GONE);
                    headerBar.setVisibility(View.VISIBLE);
                    connectPanel.setVisibility(View.VISIBLE);
                    streamImage.setImageBitmap(null);
                }
                setHeaderPill(ERROR, "Connection failed", false);
                setBanner(STATE_FAILED, "Connection failed: " + message);
            }
        });
    }

    @Override
    public void onClosed(final String reason) {
        runOnUiThread(new Runnable() {
            @Override public void run() {
                if (audioPlayer != null) {
                    audioPlayer.stop();
                    audioPlayer = null;
                }
                if (client == null && !streaming) return;
                streaming = false;
                client = null;
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                setFullscreenImmersive(false);
                streamPanel.setVisibility(View.GONE);
                headerBar.setVisibility(View.VISIBLE);
                connectPanel.setVisibility(View.VISIBLE);
                streamImage.setImageBitmap(null);
                setHeaderPill(TEXT_MUTED, "Idle", false);
                setBanner(STATE_IDLE, reason == null || reason.isEmpty() ? "Disconnected by HKM DISPLAY CONSOLE." : reason);
            }
        });
    }
}
