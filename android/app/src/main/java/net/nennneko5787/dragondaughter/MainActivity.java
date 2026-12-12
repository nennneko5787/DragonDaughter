package net.nennneko5787.dragondaughter;

import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.view.View;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

public class MainActivity extends NativeActivity {
    private static final int KIND_PROJECT = 0;
    private static final int KIND_SVG = 1;
    private static final int KIND_SVG_SHAPE = 2;
    private static final int KIND_IMAGE = 3;
    private static final int KIND_FONT = 4;

    private static final int SAVE_KIND_PROJECT = 0;
    private static final int SAVE_KIND_PNG = 1;
    private static final int SAVE_KIND_SVG = 2;

    private static final int OPEN_BASE = 1100;
    private static final int SAVE_BASE = 1200;
    private static final int MAX_FILE_BYTES = 256 * 1024 * 1024;

    private static final String[] PROJECT_MIME_TYPES = new String[]{
            "application/json",
            "text/plain",
            "application/octet-stream"
    };
    private static final String[] SVG_MIME_TYPES = new String[]{
            "image/svg+xml",
            "text/xml",
            "application/xml",
            "text/plain",
            "application/octet-stream"
    };
    private static final String[] FONT_MIME_TYPES = new String[]{
            "font/ttf",
            "font/otf",
            "font/collection",
            "application/x-font-ttf",
            "application/x-font-opentype",
            "application/octet-stream"
    };

    private static byte[] pendingSaveData;
    private static String pendingSaveName;

    private static native void nativeFilePicked(int requestCode, String fileName, byte[] data);

    private static native void nativeFileSaved(int requestCode, String fileName);

    private static native void nativeFilePickError(int requestCode, String message);

    private static native void nativeFilePickCancelled(int requestCode);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
    }

    public void openPicker(int kind) {
        runOnUiThread(() -> {
            try {
                switch (kind) {
                    case KIND_PROJECT:
                        openDocument(OPEN_BASE + KIND_PROJECT, PROJECT_MIME_TYPES);
                        break;
                    case KIND_SVG:
                        openDocument(OPEN_BASE + KIND_SVG, SVG_MIME_TYPES);
                        break;
                    case KIND_SVG_SHAPE:
                        openDocument(OPEN_BASE + KIND_SVG_SHAPE, SVG_MIME_TYPES);
                        break;
                    case KIND_IMAGE:
                        openImagePicker();
                        break;
                    case KIND_FONT:
                        openDocument(OPEN_BASE + KIND_FONT, FONT_MIME_TYPES);
                        break;
                    default:
                        nativeFilePickError(0, "不明なファイル種別です");
                        break;
                }
            } catch (Exception error) {
                nativeFilePickError(0, message(error));
            }
        });
    }

    public void saveDocument(int kind, String fileName, byte[] data) {
        runOnUiThread(() -> {
            try {
                String mime;
                switch (kind) {
                    case SAVE_KIND_PROJECT:
                        mime = "application/octet-stream";
                        break;
                    case SAVE_KIND_PNG:
                        mime = "image/png";
                        break;
                    case SAVE_KIND_SVG:
                        mime = "image/svg+xml";
                        break;
                    default:
                        nativeFilePickError(0, "不明な保存形式です");
                        return;
                }

                pendingSaveData = data;
                pendingSaveName = fileName;

                Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType(mime);
                intent.putExtra(Intent.EXTRA_TITLE, fileName);
                startActivityForResult(intent, SAVE_BASE + kind);
            } catch (Exception error) {
                clearPendingSave();
                nativeFilePickError(0, message(error));
            }
        });
    }

    private void openDocument(int requestCode, String[] mimeTypes) {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        intent.putExtra(Intent.EXTRA_MIME_TYPES, mimeTypes);
        startActivityForResult(intent, requestCode);
    }

    private void openImagePicker() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Intent intent = new Intent(MediaStore.ACTION_PICK_IMAGES);
            intent.setType("image/*");
            intent.putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, 1);
            try {
                startActivityForResult(intent, OPEN_BASE + KIND_IMAGE);
                return;
            } catch (ActivityNotFoundException ignored) {
            }
        }
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("image/*");
        startActivityForResult(intent, OPEN_BASE + KIND_IMAGE);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);

        if (requestCode >= SAVE_BASE) {
            if (resultCode == RESULT_OK && data != null && data.getData() != null
                    && pendingSaveData != null) {
                Uri uri = data.getData();
                try (OutputStream output = getContentResolver().openOutputStream(uri)) {
                    if (output == null) {
                        throw new IOException("保存先を開けません");
                    }
                    output.write(pendingSaveData);
                    String name = displayName(uri);
                    if ("file".equals(name) && pendingSaveName != null) {
                        name = pendingSaveName;
                    }
                    nativeFileSaved(requestCode, name);
                } catch (Exception error) {
                    nativeFilePickError(requestCode, message(error));
                }
            } else {
                nativeFilePickCancelled(requestCode);
            }
            clearPendingSave();
            return;
        }

        if (requestCode >= OPEN_BASE) {
            if (resultCode != RESULT_OK || data == null || data.getData() == null) {
                nativeFilePickCancelled(requestCode);
                return;
            }
            Uri uri = data.getData();
            try (InputStream input = getContentResolver().openInputStream(uri)) {
                if (input == null) {
                    throw new IOException("ファイルを開けません");
                }
                String name = displayName(uri);
                byte[] bytes = readAll(input);
                if (requestCode == OPEN_BASE + KIND_IMAGE && !isPng(bytes) && !isJpeg(bytes)) {
                    byte[] converted = toJpeg(bytes);
                    if (converted != null) {
                        bytes = converted;
                        name = replaceExtension(name, "jpg");
                    }
                }
                nativeFilePicked(requestCode, name, bytes);
            } catch (Exception error) {
                nativeFilePickError(requestCode, message(error));
            }
        }
    }

    private void clearPendingSave() {
        pendingSaveData = null;
        pendingSaveName = null;
    }

    private String displayName(Uri uri) {
        try (Cursor cursor = getContentResolver().query(
                uri,
                new String[]{OpenableColumns.DISPLAY_NAME},
                null,
                null,
                null)) {
            if (cursor != null && cursor.moveToFirst()) {
                int index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (index >= 0) {
                    String name = cursor.getString(index);
                    if (name != null && !name.isEmpty()) {
                        return name;
                    }
                }
            }
        } catch (Exception ignored) {
        }
        return "file";
    }

    private static byte[] readAll(InputStream input) throws IOException {
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        byte[] buffer = new byte[8192];
        int total = 0;
        int read;
        while ((read = input.read(buffer)) != -1) {
            total += read;
            if (total > MAX_FILE_BYTES) {
                throw new IOException("ファイルが大きすぎます");
            }
            output.write(buffer, 0, read);
        }
        return output.toByteArray();
    }

    private static boolean isPng(byte[] bytes) {
        return bytes.length >= 4
                && (bytes[0] & 0xFF) == 0x89
                && bytes[1] == 'P'
                && bytes[2] == 'N'
                && bytes[3] == 'G';
    }

    private static boolean isJpeg(byte[] bytes) {
        return bytes.length >= 3
                && (bytes[0] & 0xFF) == 0xFF
                && (bytes[1] & 0xFF) == 0xD8
                && (bytes[2] & 0xFF) == 0xFF;
    }

    private static byte[] toJpeg(byte[] bytes) {
        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, bounds);
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) {
            return null;
        }

        int sampleSize = 1;
        while (bounds.outWidth / sampleSize > 4096 || bounds.outHeight / sampleSize > 4096) {
            sampleSize *= 2;
        }

        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inSampleSize = sampleSize;
        Bitmap bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        if (bitmap == null) {
            return null;
        }
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        boolean ok = bitmap.compress(Bitmap.CompressFormat.JPEG, 92, output);
        bitmap.recycle();
        return ok ? output.toByteArray() : null;
    }

    private static String replaceExtension(String name, String extension) {
        int dot = name.lastIndexOf('.');
        String stem = dot > 0 ? name.substring(0, dot) : name;
        return stem + "." + extension;
    }

    private static String message(Exception error) {
        String message = error.getMessage();
        return message == null || message.isEmpty() ? error.toString() : message;
    }
}
