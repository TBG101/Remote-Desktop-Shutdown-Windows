package com.rdesk.remotecontrol

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Bundle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  private var multicastLock: WifiManager.MulticastLock? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onResume() {
    super.onResume()
    acquireMulticastLock()
  }

  override fun onPause() {
    releaseMulticastLock()
    super.onPause()
  }

  private fun acquireMulticastLock() {
    try {
      val lock = multicastLock ?: run {
        val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
          ?: return
        wifi.createMulticastLock("rdesk_mdns").apply {
          setReferenceCounted(false)
          multicastLock = this
        }
      }
      if (!lock.isHeld) {
        lock.acquire()
      }
    } catch (_: Throwable) {
    }
  }

  private fun releaseMulticastLock() {
    try {
      multicastLock?.let { lock ->
        if (lock.isHeld) {
          lock.release()
        }
      }
    } catch (_: Throwable) {
    }
  }
}
