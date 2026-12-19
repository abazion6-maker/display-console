package com.displayconsole.viewer;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;

/**
 * Minimal zero-dependency ContentProvider serving only downloaded update APKs
 * from the app's private cache/updates/ directory to the Android package installer.
 */
public final class UpdateFileProvider extends ContentProvider {
    public static final String AUTHORITY = "com.displayconsole.viewer.updates";

    public static Uri uriFor(String fileName) {
        return Uri.parse("content://" + AUTHORITY + "/updates/" + Uri.encode(fileName));
    }

    private File resolveSafe(Uri uri) throws FileNotFoundException {
        if (getContext() == null) throw new FileNotFoundException("no context");
        String seg = uri.getLastPathSegment();
        if (seg == null || seg.isEmpty() || !seg.endsWith(".apk") || seg.contains("..") || seg.contains("/")) {
            throw new FileNotFoundException("invalid apk path");
        }
        File dir = new File(getContext().getCacheDir(), "updates");
        File f = new File(dir, seg);
        try {
            String base = dir.getCanonicalPath() + File.separator;
            if (!f.getCanonicalPath().startsWith(base) || !f.exists()) {
                throw new FileNotFoundException("file not found");
            }
        } catch (IOException e) {
            throw new FileNotFoundException(e.getMessage());
        }
        return f;
    }

    @Override public boolean onCreate() { return true; }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        File f = resolveSafe(uri);
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        return "application/vnd.android.package-archive";
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) {
        try {
            File f = resolveSafe(uri);
            String[] cols = projection != null ? projection : new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
            MatrixCursor cursor = new MatrixCursor(cols, 1);
            Object[] row = new Object[cols.length];
            for (int i = 0; i < cols.length; i++) {
                if (OpenableColumns.DISPLAY_NAME.equals(cols[i])) row[i] = f.getName();
                else if (OpenableColumns.SIZE.equals(cols[i])) row[i] = f.length();
            }
            cursor.addRow(row);
            return cursor;
        } catch (FileNotFoundException e) {
            return null;
        }
    }

    @Override public Uri insert(Uri uri, ContentValues values) { return null; }
    @Override public int delete(Uri uri, String selection, String[] selectionArgs) { return 0; }
    @Override public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) { return 0; }
}
