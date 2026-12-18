package com.displayconsole.viewer;

import android.app.Activity;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.MotionEvent;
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
import android.widget.Toast;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Display Viewer for Android: discovers Display Consoles on the local network
 * or connects to a typed address, signs in with the optional 8-character
 * encryption password, and renders the streamed desktop frames.
 */
public class MainActivity extends Activity implements ViewerClient.Listener {

    // Palette shared with the desktop Display Viewer (see src/theme.rs).
    private static final int BG_MAIN = Color.parseColor("#041604");
    private static final int BG_CARD = Color.parseColor("#08240C");
    private static final int BG_CARD_SOFT = Color.parseColor("#061D09");
    private static final int BORDER_SOFT = Color.parseColor("#144E1E");
    private static final int ACCENT = Color.parseColor("#36B036");
    private static final int ACCENT_BRIGHT = Color.parseColor("#6CBF82");
    private static final int TEXT_PRIMARY = Color.parseColor("#E0EFE4");
    private static final int TEXT_TITLE = Color.parseColor("#B5DCBE");
    private static final int TEXT_SECONDARY = Color.parseColor("#B0B3B1");
    private static final int TEXT_MUTED = Color.parseColor("#78927E");
    private static final int WARN = Color.parseColor("#ECB852");
    private static final int ERROR = Color.parseColor("#EE7063");
    private static final int FAIL_FILL = Color.parseColor("#301412");
    private static final int BUSY_FILL = Color.parseColor("#2E240E");

    private static final int STATE_IDLE = 0;
    private static final int STATE_BUSY = 1;
    private static final int STATE_STREAMING = 2;
    private static final int STATE_FAILED = 3;

    private LinearLayout headerBar;
    private View statusDot;
    private TextView headerStatus;
    private ScrollView connectPanel;
    private TextView statusBanner;
    private Button scanButton;
    private ProgressBar scanProgress;
    private TextView scanLabel;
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
    private Button streamDisconnectButton;

    private final ExecutorService networkPool = Executors.newCachedThreadPool();
    private final ExecutorService decodePool = Executors.newSingleThreadExecutor();

    private final List<ViewerClient.ConsoleInfo> consoles = new ArrayList<>();
    private ViewerClient.ConsoleInfo selected;
    private ViewerClient client;
    private boolean scanning;
    private volatile boolean streaming;

    // Frame pipeline: network thread offers the newest JPEG, decode thread turns
    // it into a Bitmap, intermediate frames are dropped when decoding is busy.
    private final Object frameLock = new Object();
    private byte[] pendingJpeg;
    private long pendingSeq;
    private boolean decodeRunning;
    private final AtomicLong framesReceived = new AtomicLong();
    private final AtomicLong bytesReceived = new AtomicLong();
    private int sessionFps = 30;
    private long connectedAtMs;
    private long lastUiStatsAt;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().setStatusBarColor(Color.parseColor("#017828"));
        getWindow().setNavigationBarColor(BG_MAIN);
        setContentView(R.layout.activity_main);

        headerBar = findViewById(R.id.headerBar);
        statusDot = findViewById(R.id.statusDot);
        headerStatus = findViewById(R.id.headerStatus);
        connectPanel = findViewById(R.id.connectPanel);
        statusBanner = findViewById(R.id.statusBanner);
        scanButton = findViewById(R.id.scanButton);
        scanProgress = findViewById(R.id.scanProgress);
        scanLabel = findViewById(R.id.scanLabel);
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
        streamDisconnectButton = findViewById(R.id.streamDisconnectButton);

        setHeaderPill(TEXT_MUTED, "Idle");
        setBanner(STATE_IDLE, "Ready. Scan for consoles to find your PC.");

        scanButton.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { scanConsoles(); }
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
                streamOverlay.setVisibility(streamOverlay.getVisibility() == View.VISIBLE ? View.GONE : View.VISIBLE);
            }
        });

        // Match the desktop viewer's automatic first scan.
        scanConsoles();
    }

    @Override
    protected void onDestroy() {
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

    // ------------------------------------------------------------------
    // Visual helpers
    // ------------------------------------------------------------------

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
            statusBanner.setBackground(rounded(FAIL_FILL, ERROR, 1, 7));
        } else if (state == STATE_BUSY) {
            statusBanner.setTextColor(TEXT_PRIMARY);
            statusBanner.setBackground(rounded(BUSY_FILL, WARN, 1, 7));
        } else if (state == STATE_STREAMING) {
            statusBanner.setTextColor(TEXT_PRIMARY);
            statusBanner.setBackground(rounded(BG_CARD_SOFT, ACCENT_BRIGHT, 1, 7));
        } else {
            statusBanner.setTextColor(TEXT_SECONDARY);
            statusBanner.setBackground(rounded(BG_CARD_SOFT, BORDER_SOFT, 1, 7));
        }
    }

    private void setHeaderPill(int color, String text) {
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
    }

    private void setScanningUi(boolean busy) {
        scanProgress.setVisibility(busy ? View.VISIBLE : View.GONE);
        scanLabel.setVisibility(busy ? View.VISIBLE : View.GONE);
        scanButton.setEnabled(!busy);
    }

    // ------------------------------------------------------------------
    // Actions
    // ------------------------------------------------------------------

    private void scanConsoles() {
        if (scanning) return;
        scanning = true;
        setScanningUi(true);
        setBanner(STATE_BUSY, "Scanning the local network for Display Consoles...");
        networkPool.execute(new Runnable() {
            @Override public void run() {
                final List<ViewerClient.ConsoleInfo> found = ViewerClient.discover(ViewerClient.DISCOVERY_PORT, 1600);
                runOnUiThread(new Runnable() {
                    @Override public void run() {
                        scanning = false;
                        setScanningUi(false);
                        mergeConsoles(found, false);
                        if (found.isEmpty()) {
                            setBanner(STATE_IDLE, "No consoles found. Make sure the Console is running with the server ON.");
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
            row.setBackground(rounded(BG_CARD_SOFT, isSelected ? ACCENT_BRIGHT : BORDER_SOFT, 1, 7));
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
            select.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    selected = c;
                    updateSelectedLabel();
                    renderConsoles();
                    setBanner(STATE_IDLE, "Using " + c.ip + ":" + c.port + ". Click Connect to link to " + c.host + ".");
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
            setBanner(STATE_FAILED, "Type the Console's address (for example 192.168.1.20 or its PC name) first.");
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
                            setBanner(STATE_IDLE, "Using " + info.ip + ":" + info.port + ". Click Connect to link to " + text + ".");
                        }
                    });
                } catch (final Exception e) {
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            setBanner(STATE_FAILED, "Could not find \"" + text + "\". Check the address shown on the Console's Connect a Viewer page.");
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
        if (selected == null) {
            setBanner(STATE_FAILED, "Select a console first, or type its address in Console address and click Use address.");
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
            decodeRunning = false;
        }
        sessionFps = 30;
        connectedAtMs = System.currentTimeMillis();
        lastUiStatsAt = 0;
        streaming = true;
        setHeaderPill(WARN, "Connecting...");
        setBanner(STATE_BUSY, "Connecting to " + target.name + " (" + target.ip + ")...");
        final String deviceName = (Build.MANUFACTURER + " " + Build.MODEL).trim();
        ViewerClient c = new ViewerClient();
        client = c;
        c.start(target.ip, target.port, password, deviceName, this);
    }

    private void disconnect(boolean userInitiated) {
        if (client != null) {
            client.stop();
            client = null;
        }
        streaming = false;
        getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        synchronized (frameLock) {
            pendingJpeg = null;
            decodeRunning = false;
        }
        streamImage.setImageBitmap(null);
        streamPanel.setVisibility(View.GONE);
        connectPanel.setVisibility(View.VISIBLE);
        setHeaderPill(TEXT_MUTED, "Idle");
        if (userInitiated) {
            setBanner(STATE_IDLE, "Disconnected.");
        }
    }

    private void showStreamPanel() {
        connectPanel.setVisibility(View.GONE);
        streamPanel.setVisibility(View.VISIBLE);
        streamWaiting.setVisibility(View.VISIBLE);
        streamOverlay.setVisibility(View.VISIBLE);
        streamStatus.setText("Connected \u00B7 waiting for frames");
        streamStats.setText("0 frames \u00B7 0 MB \u00B7 0 ms");
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    }

    private void hideKeyboard() {
        View v = getCurrentFocus();
        if (v != null) {
            InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) imm.hideSoftInputFromWindow(v.getWindowToken(), 0);
        }
    }

    // ------------------------------------------------------------------
    // ViewerClient.Listener (called on the network thread)
    // ------------------------------------------------------------------

    @Override
    public void onStage(String stage, String message) {
        final String msg = message;
        runOnUiThread(new Runnable() {
            @Override public void run() {
                if (!streaming) return;
                setHeaderPill(WARN, "Connecting...");
                setBanner(STATE_BUSY, msg);
            }
        });
    }

    @Override
    public void onFrame(byte[] jpeg, long seq, int fps, long frames, long bytes) {
        sessionFps = fps > 0 ? fps : 30;
        framesReceived.set(frames);
        bytesReceived.set(bytes);
        boolean startDecode = false;
        synchronized (frameLock) {
            pendingJpeg = jpeg;
            pendingSeq = seq;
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
        while (true) {
            byte[] data;
            long seq;
            synchronized (frameLock) {
                if (pendingJpeg == null || !streaming) {
                    decodeRunning = false;
                    return;
                }
                data = pendingJpeg;
                pendingJpeg = null;
                seq = pendingSeq;
            }
            Bitmap bmp = BitmapFactory.decodeByteArray(data, 0, data.length);
            if (bmp != null) {
                final Bitmap frameBmp = bmp;
                final int jpegLen = data.length;
                final long frameSeq = seq;
                runOnUiThread(new Runnable() {
                    @Override public void run() { applyFrame(frameBmp, frameSeq, jpegLen); }
                });
            }
        }
    }

    private void applyFrame(Bitmap bmp, long seq, int jpegLen) {
        if (!streaming) return;
        if (streamPanel.getVisibility() != View.VISIBLE) showStreamPanel();
        streamImage.setImageBitmap(bmp);
        streamImage.setVisibility(View.VISIBLE);
        streamWaiting.setVisibility(View.GONE);
        setHeaderPill(ACCENT_BRIGHT, "Streaming");
        long now = System.currentTimeMillis();
        if (now - lastUiStatsAt >= 120 || lastUiStatsAt == 0) {
            lastUiStatsAt = now;
            long frames = framesReceived.get();
            long bytes = bytesReceived.get();
            long latencyMs = Math.max(0, now - connectedAtMs);
            String status = "Connected \u00B7 receiving frames at " + sessionFps + " fps";
            streamStatus.setText(status);
            streamStats.setText(frames + " frames \u00B7 " + (bytes / 1048576L) + " MB \u00B7 " + latencyMs + " ms");
            setBanner(STATE_STREAMING, status);
        }
    }

    @Override
    public void onError(final String message) {
        runOnUiThread(new Runnable() {
            @Override public void run() {
                if (client == null && !streaming) return;
                boolean wasStreaming = streaming;
                streaming = false;
                client = null;
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                if (wasStreaming) {
                    streamPanel.setVisibility(View.GONE);
                    connectPanel.setVisibility(View.VISIBLE);
                    streamImage.setImageBitmap(null);
                }
                setHeaderPill(ERROR, "Connection failed");
                setBanner(STATE_FAILED, "Connection failed: " + message);
            }
        });
    }

    @Override
    public void onClosed(final String reason) {
        runOnUiThread(new Runnable() {
            @Override public void run() {
                if (client == null && !streaming) return;
                streaming = false;
                client = null;
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                streamPanel.setVisibility(View.GONE);
                connectPanel.setVisibility(View.VISIBLE);
                streamImage.setImageBitmap(null);
                setHeaderPill(TEXT_MUTED, "Idle");
                setBanner(STATE_IDLE, reason == null || reason.isEmpty() ? "Disconnected by the console." : reason);
            }
        });
    }
}
