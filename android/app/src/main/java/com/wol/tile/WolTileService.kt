package com.wol.tile

import android.os.Build
import android.os.Handler
import android.os.Looper
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import androidx.preference.PreferenceManager
import java.util.concurrent.Executors

class WolTileService : TileService() {
    private val executor = Executors.newSingleThreadExecutor()
    private val mainHandler = Handler(Looper.getMainLooper())
    private var resetRunnable: Runnable? = null

    override fun onStartListening() {
        super.onStartListening()
        resetTile()
    }

    override fun onClick() {
        super.onClick()
        val prefs = PreferenceManager.getDefaultSharedPreferences(this)
        val endpoint = prefs.getString("endpoint_url", "").orEmpty().trim()
        val target = prefs.getString("target_name", "").orEmpty().trim()

        if (endpoint.isEmpty() || target.isEmpty()) {
            updateTile(Tile.STATE_INACTIVE, "Long-press to set up")
            scheduleReset()
            return
        }

        updateTile(Tile.STATE_ACTIVE, "Waking...")
        executor.execute {
            val result = WolClient.wake(endpoint, target)
            mainHandler.post {
                result.fold(
                    onSuccess = {
                        updateTile(Tile.STATE_ACTIVE, "Sent!")
                    },
                    onFailure = { err ->
                        val msg = err.message?.take(32) ?: "Failed"
                        updateTile(Tile.STATE_INACTIVE, msg)
                    }
                )
                scheduleReset()
            }
        }
    }

    override fun onDestroy() {
        resetRunnable?.let { mainHandler.removeCallbacks(it) }
        executor.shutdownNow()
        super.onDestroy()
    }

    private fun resetTile() {
        val prefs = PreferenceManager.getDefaultSharedPreferences(this)
        val endpoint = prefs.getString("endpoint_url", "").orEmpty().trim()
        val target = prefs.getString("target_name", "").orEmpty().trim()
        val subtitle = if (endpoint.isNotEmpty() && target.isNotEmpty()) target else "Not configured"
        updateTile(Tile.STATE_INACTIVE, subtitle)
    }

    private fun scheduleReset() {
        resetRunnable?.let { mainHandler.removeCallbacks(it) }
        val r = Runnable { resetTile() }
        resetRunnable = r
        mainHandler.postDelayed(r, 3000)
    }

    private fun updateTile(state: Int, subtitle: String) {
        val tile = qsTile ?: return
        tile.state = state
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            tile.subtitle = subtitle
        }
        tile.updateTile()
    }
}
