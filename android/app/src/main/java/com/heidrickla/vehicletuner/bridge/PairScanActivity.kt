package com.heidrickla.vehicletuner.bridge

import android.Manifest
import android.content.pm.PackageManager
import android.os.Bundle
import android.util.Size
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.heidrickla.qr.QrDecoder
import com.heidrickla.relayclient.Pairing
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/**
 * Scans the relay's pairing QR with the camera and stores the pairing. Decoding is the app's own
 * (the qr module), so no scanner library or Play service is involved and no frame leaves the phone.
 */
class PairScanActivity : ComponentActivity() {
    private val analysis: ExecutorService = Executors.newSingleThreadExecutor()
    private var hint by mutableStateOf("Point the camera at the relay's pairing QR.")
    private var granted by mutableStateOf(false)
    @Volatile private var done = false

    private val askCamera = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        granted = ok
        if (!ok) hint = "The camera permission is needed to scan the pairing QR."
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        granted = checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED
        if (!granted) askCamera.launch(Manifest.permission.CAMERA)
        setContent {
            MaterialTheme(colorScheme = darkColorScheme()) {
                Surface(Modifier.fillMaxSize()) {
                    Column(
                        Modifier.safeDrawingPadding().padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Text("Scan pairing QR", style = MaterialTheme.typography.headlineSmall)
                        if (granted) {
                            AndroidView(
                                factory = { ctx -> PreviewView(ctx).also { bindCamera(it) } },
                                modifier = Modifier.fillMaxWidth().aspectRatio(3f / 4f),
                            )
                        } else {
                            Button(onClick = { askCamera.launch(Manifest.permission.CAMERA) }) { Text("Allow camera") }
                        }
                        Text(hint)
                        OutlinedButton(onClick = { finish() }) { Text("Cancel") }
                    }
                }
            }
        }
    }

    override fun onDestroy() {
        analysis.shutdown()
        super.onDestroy()
    }

    private fun bindCamera(view: PreviewView) {
        val future = ProcessCameraProvider.getInstance(this)
        future.addListener({
            val provider = future.get()
            val preview = Preview.Builder().build().also { it.setSurfaceProvider(view.surfaceProvider) }
            val selector = ResolutionSelector.Builder()
                .setResolutionStrategy(
                    ResolutionStrategy(Size(1280, 720), ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER),
                )
                .build()
            val frames = ImageAnalysis.Builder()
                .setResolutionSelector(selector)
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .build()
            frames.setAnalyzer(analysis) { image -> image.use { scan(it) } }
            provider.unbindAll()
            provider.bindToLifecycle(this, CameraSelector.DEFAULT_BACK_CAMERA, preview, frames)
        }, ContextCompat.getMainExecutor(this))
    }

    /** Decodes the frame's luminance plane; a pairing code is stored and closes the screen. */
    private fun scan(image: ImageProxy) {
        if (done) return
        val plane = image.planes[0]
        val w = image.width
        val h = image.height
        val buf = plane.buffer
        val lum = ByteArray(w * h)
        for (y in 0 until h) {
            buf.position(y * plane.rowStride)
            buf.get(lum, y * w, w)
        }
        val text = QrDecoder.decode(lum, w, h)?.text ?: return
        val pairing = Pairing.fromQr(text)
        if (pairing == null) {
            runOnUiThread { hint = "That QR is not a relay pairing code." }
            return
        }
        done = true
        PairingStore(this).save(pairing)
        BridgeStatus.log("Paired as ${pairing.name} with the relay at ${pairing.relayLabel}")
        runOnUiThread {
            setResult(RESULT_OK)
            finish()
        }
    }
}
