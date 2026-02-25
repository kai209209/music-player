<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { convertFileSrc } from '@tauri-apps/api/core'
import { invoke } from '@tauri-apps/api/core'

interface Track {
  id: string
  name: string
  path: string
}

interface AudioMetadata {
  title: string | null
  artist: string | null
  album: string | null
  duration: number | null
  cover: string | null
  lyrics: string | null
  needs_conversion: boolean | null
  converted_path: string | null
}

const playlist = ref<Track[]>([])
const currentIndex = ref(-1)
const isPlaying = ref(false)
const isShuffle = ref(false)
const currentTime = ref(0)
const duration = ref(0)
const volume = ref(80)
const isMuted = ref(false)
const audioRef = ref<HTMLAudioElement | null>(null)
const previousVolume = ref(80)
const currentMetadata = ref<AudioMetadata | null>(null)
const showLyrics = ref(false)

const currentTrack = computed(() => {
  if (currentIndex.value >= 0 && currentIndex.value < playlist.value.length) {
    return playlist.value[currentIndex.value]
  }
  return null
})

function generateId(): string {
  return Math.random().toString(36).substring(2, 15)
}

function getFileName(path: string): string {
  const parts = path.split(/[\\/]/)
  return parts[parts.length - 1] || path
}

async function openFiles() {
  const selected = await open({
    multiple: true,
    directory: false,
    filters: [{
      name: 'Audio',
      extensions: ['mp3', 'wav', 'ogg', 'flac', 'ape']
    }]
  })

  if (selected) {
    const files = Array.isArray(selected) ? selected : [selected]
    addFilesToPlaylist(files)
  }
}

async function openFolder() {
  const selected = await open({
    multiple: false,
    directory: true,
    filters: [{
      name: 'Audio',
      extensions: ['mp3', 'wav', 'ogg', 'flac', 'ape']
    }]
  })

  if (selected && typeof selected === 'string') {
    const files = await getAudioFilesFromFolder(selected)
    addFilesToPlaylist(files)
  }
}

async function getAudioFilesFromFolder(folderPath: string): Promise<string[]> {
  const audioExtensions = ['mp3', 'wav', 'ogg', 'flac', 'ape']
  const files: string[] = []

  try {
    const { readDir } = await import('@tauri-apps/plugin-fs')
    const entries = await readDir(folderPath)

    for (const entry of entries) {
      if (entry.isFile && entry.name) {
        const ext = entry.name.split('.').pop()?.toLowerCase()
        if (ext && audioExtensions.includes(ext)) {
          files.push(folderPath + '/' + entry.name)
        }
      }
    }
  } catch (err) {
    console.error('Error reading folder:', err)
  }

  return files
}

function addFilesToPlaylist(paths: string[]) {
  const newTracks: Track[] = paths
    .filter(path => {
      const ext = path.split('.').pop()?.toLowerCase()
      return ['mp3', 'wav', 'ogg', 'flac', 'ape'].includes(ext || '')
    })
    .map(path => ({
      id: generateId(),
      name: getFileName(path),
      path
    }))

  if (newTracks.length > 0) {
    playlist.value = [...playlist.value, ...newTracks]

    if (currentIndex.value === -1) {
      currentIndex.value = 0
      loadAndPlay()
    }
  }
}

function getAudioSrc(path: string): string {
  try {
    return convertFileSrc(path)
  } catch {
    return path
  }
}

function loadAndPlay() {
  if (!audioRef.value || !currentTrack.value) return

  const audioSrc = getAudioSrc(currentTrack.value.path)
  audioRef.value.src = audioSrc
  audioRef.value.load()
  audioRef.value.play().then(() => {
    isPlaying.value = true
  }).catch(err => {
    console.error('Play error:', err)
  })

  loadMetadata()
}

async function loadMetadata() {
  if (!currentTrack.value) return

  try {
    const metadata = await invoke<AudioMetadata>('get_audio_metadata', {
      path: currentTrack.value.path
    })
    currentMetadata.value = metadata
    
    if (metadata.duration) {
      duration.value = metadata.duration
    }
    
    if (metadata.needs_conversion && metadata.converted_path && audioRef.value) {
      audioRef.value.src = getAudioSrc(metadata.converted_path)
      audioRef.value.load()
      audioRef.value.play().then(() => {
        isPlaying.value = true
      }).catch(err => {
        console.error('Play converted file error:', err)
      })
    }
  } catch (err) {
    console.error('Failed to load metadata:', err)
    currentMetadata.value = null
  }
}

function toggleLyrics() {
  showLyrics.value = !showLyrics.value
}

function togglePlay() {
  if (!audioRef.value || !currentTrack.value) {
    if (playlist.value.length > 0) {
      currentIndex.value = 0
      loadAndPlay()
    }
    return
  }

  if (isPlaying.value) {
    audioRef.value.pause()
  } else {
    audioRef.value.play()
  }
  isPlaying.value = !isPlaying.value
}

function playTrack(index: number) {
  currentIndex.value = index
  loadAndPlay()
}

function playPrevious() {
  if (playlist.value.length === 0) return

  if (isShuffle.value) {
    currentIndex.value = Math.floor(Math.random() * playlist.value.length)
  } else {
    currentIndex.value = (currentIndex.value - 1 + playlist.value.length) % playlist.value.length
  }
  loadAndPlay()
}

function playNext() {
  if (playlist.value.length === 0) return

  if (isShuffle.value) {
    currentIndex.value = Math.floor(Math.random() * playlist.value.length)
  } else {
    currentIndex.value = (currentIndex.value + 1) % playlist.value.length
  }
  loadAndPlay()
}

function clearPlaylist() {
  if (audioRef.value) {
    audioRef.value.pause()
    audioRef.value.src = ''
  }
  playlist.value = []
  currentIndex.value = -1
  isPlaying.value = false
  currentTime.value = 0
  duration.value = 0
  currentMetadata.value = null
}

function toggleShuffle() {
  isShuffle.value = !isShuffle.value
}

function toggleMute() {
  if (!audioRef.value) return

  if (isMuted.value) {
    audioRef.value.volume = previousVolume.value / 100
    volume.value = previousVolume.value
    isMuted.value = false
  } else {
    previousVolume.value = volume.value
    audioRef.value.volume = 0
    volume.value = 0
    isMuted.value = true
  }
}

function handleTimeUpdate() {
  if (audioRef.value) {
    currentTime.value = audioRef.value.currentTime
  }
}

function handleLoadedMetadata() {
  if (audioRef.value) {
    duration.value = audioRef.value.duration
  }
}

function handleEnded() {
  playNext()
}

function handleSeek(event: Event) {
  const target = event.target as HTMLInputElement
  if (audioRef.value) {
    audioRef.value.currentTime = parseFloat(target.value)
  }
}

function handleVolumeChange(event: Event) {
  const target = event.target as HTMLInputElement
  const newVolume = parseInt(target.value)
  volume.value = newVolume
  isMuted.value = newVolume === 0

  if (audioRef.value) {
    audioRef.value.volume = newVolume / 100
  }
}

function formatTime(seconds: number): string {
  if (isNaN(seconds) || !isFinite(seconds)) return '00:00'
  const mins = Math.floor(seconds / 60)
  const secs = Math.floor(seconds % 60)
  return `${mins.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`
}

onMounted(() => {
  if (audioRef.value) {
    audioRef.value.volume = volume.value / 100
  }
})
</script>

<template>
  <div class="player">
    <audio
      ref="audioRef"
      @timeupdate="handleTimeUpdate"
      @loadedmetadata="handleLoadedMetadata"
      @ended="handleEnded"
      @play="isPlaying = true"
      @pause="isPlaying = false"
    ></audio>

    <div class="header">
      <h1>🎵 Music Player</h1>
      <div class="header-buttons">
        <button class="btn-open" @click="openFolder">📁 Open Folder</button>
        <button class="btn-open" @click="openFiles">+ Open Files</button>
      </div>
    </div>

    <div class="main">
      <div class="info-panel">
        <div class="album-cover">
          <img 
            v-if="currentMetadata?.cover" 
            :src="currentMetadata.cover" 
            alt="Album Cover"
          />
          <div v-else class="cover-placeholder">
            🎵
          </div>
        </div>
        
        <div class="track-details">
          <div class="track-title-display">
            {{ currentMetadata?.title || currentTrack?.name || 'No track selected' }}
          </div>
          <div class="track-artist">
            {{ currentMetadata?.artist || 'Unknown Artist' }}
          </div>
          <div class="track-album">
            {{ currentMetadata?.album || '' }}
          </div>
          
          <div class="track-info">
            <div class="track-time">
              {{ formatTime(currentTime) }} / {{ formatTime(duration) }}
            </div>
          </div>

          <div class="progress-container">
            <input
              type="range"
              class="progress-bar"
              :min="0"
              :max="duration || 100"
              :value="currentTime"
              @input="handleSeek"
            />
          </div>

          <button 
            v-if="currentMetadata?.lyrics" 
            class="btn-lyrics" 
            @click="toggleLyrics"
          >
            📝 Lyrics
          </button>
        </div>

        <div v-if="showLyrics && currentMetadata?.lyrics" class="lyrics-panel">
          <div class="lyrics-header">
            <span>Lyrics</span>
            <button class="btn-close" @click="showLyrics = false">✕</button>
          </div>
          <div class="lyrics-content">
            {{ currentMetadata.lyrics }}
          </div>
        </div>
      </div>

      <div class="playlist-panel">
        <div class="playlist-header">
          <span>Playlist ({{ playlist.length }})</span>
          <button 
            v-if="playlist.length > 0" 
            class="btn-clear" 
            @click="clearPlaylist"
          >
            🗑 Clear
          </button>
        </div>
        <div class="playlist">
          <div
            v-for="(track, index) in playlist"
            :key="track.id"
            class="playlist-item"
            :class="{ active: index === currentIndex }"
            @click="playTrack(index)"
          >
            <span class="track-index">{{ index + 1 }}</span>
            <span class="track-title">{{ track.name }}</span>
            <span v-if="index === currentIndex && isPlaying" class="playing-icon">▶</span>
          </div>
          <div v-if="playlist.length === 0" class="empty-playlist">
            Click "Open Files" to add music
          </div>
        </div>
      </div>
    </div>

    <div class="controls">
      <button class="btn-control" @click="toggleShuffle" :class="{ active: isShuffle }" title="Shuffle">
        🔀
      </button>
      <button class="btn-control" @click="playPrevious" title="Previous">
        ⏮
      </button>
      <button class="btn-play" @click="togglePlay" title="Play/Pause">
        {{ isPlaying ? '⏸' : '▶' }}
      </button>
      <button class="btn-control" @click="playNext" title="Next">
        ⏭
      </button>
      <div class="volume-control">
        <button class="btn-control" @click="toggleMute" title="Mute">
          {{ isMuted || volume === 0 ? '🔇' : volume > 50 ? '🔊' : '🔉' }}
        </button>
        <input
          type="range"
          class="volume-bar"
          min="0"
          max="100"
          :value="volume"
          @input="handleVolumeChange"
        />
      </div>
    </div>
  </div>
</template>

<style scoped>
.player {
  width: 100%;
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: linear-gradient(180deg, #f8f9fa 0%, #e9ecef 100%);
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
}

.header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 20px 30px;
  background: white;
  box-shadow: 0 2px 10px rgba(0, 0, 0, 0.05);
}

.header h1 {
  font-size: 24px;
  font-weight: 600;
  color: #333;
  margin: 0;
}

.header-buttons {
  display: flex;
  gap: 10px;
}

.btn-open {
  padding: 10px 20px;
  background: #4a90d9;
  color: white;
  border: none;
  border-radius: 8px;
  font-size: 14px;
  cursor: pointer;
  transition: background 0.2s;
}

.btn-open:hover {
  background: #357abd;
}

.main {
  flex: 1;
  display: flex;
  flex-direction: column;
  padding: 20px 30px;
  gap: 20px;
  overflow: hidden;
}

.info-panel {
  background: white;
  border-radius: 16px;
  padding: 24px;
  box-shadow: 0 2px 15px rgba(0, 0, 0, 0.05);
  display: flex;
  gap: 30px;
  position: relative;
}

.album-cover {
  width: 200px;
  height: 200px;
  flex-shrink: 0;
}

.album-cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  border-radius: 12px;
}

.cover-placeholder {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 80px;
  background: linear-gradient(135deg, #e9ecef 0%, #dee2e6 100%);
  border-radius: 12px;
}

.track-details {
  flex: 1;
  display: flex;
  flex-direction: column;
  justify-content: center;
}

.track-title-display {
  font-size: 24px;
  font-weight: 700;
  color: #333;
  margin-bottom: 8px;
}

.track-artist {
  font-size: 16px;
  color: #666;
  margin-bottom: 4px;
}

.track-album {
  font-size: 14px;
  color: #999;
  margin-bottom: 16px;
}

.btn-lyrics {
  margin-top: 12px;
  padding: 8px 16px;
  background: #6c5ce7;
  color: white;
  border: none;
  border-radius: 8px;
  font-size: 14px;
  cursor: pointer;
  transition: background 0.2s;
  align-self: flex-start;
}

.btn-lyrics:hover {
  background: #5b4cc4;
}

.lyrics-panel {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  width: 80%;
  max-width: 500px;
  max-height: 60vh;
  background: white;
  border-radius: 16px;
  box-shadow: 0 10px 40px rgba(0, 0, 0, 0.2);
  z-index: 100;
  overflow: hidden;
}

.lyrics-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 16px 20px;
  background: #f8f9fa;
  border-bottom: 1px solid #e9ecef;
}

.lyrics-header span {
  font-size: 16px;
  font-weight: 600;
  color: #333;
}

.btn-close {
  background: none;
  border: none;
  font-size: 20px;
  cursor: pointer;
  color: #666;
}

.lyrics-content {
  padding: 20px;
  max-height: 400px;
  overflow-y: auto;
  white-space: pre-wrap;
  font-size: 14px;
  line-height: 1.8;
  color: #333;
}

.track-info {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
}

.track-name {
  font-size: 18px;
  font-weight: 600;
  color: #333;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 70%;
}

.track-time {
  font-size: 14px;
  color: #666;
  font-variant-numeric: tabular-nums;
}

.progress-container {
  width: 100%;
}

.progress-bar {
  width: 100%;
  height: 6px;
  -webkit-appearance: none;
  appearance: none;
  background: #e9ecef;
  border-radius: 3px;
  outline: none;
  cursor: pointer;
}

.progress-bar::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  width: 14px;
  height: 14px;
  background: #4a90d9;
  border-radius: 50%;
  cursor: pointer;
  transition: transform 0.1s;
}

.progress-bar::-webkit-slider-thumb:hover {
  transform: scale(1.2);
}

.playlist-panel {
  flex: 1;
  background: white;
  border-radius: 16px;
  box-shadow: 0 2px 15px rgba(0, 0, 0, 0.05);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.playlist-header {
  padding: 16px 20px;
  font-size: 16px;
  font-weight: 600;
  color: #333;
  border-bottom: 1px solid #e9ecef;
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.btn-clear {
  padding: 6px 12px;
  background: #ff6b6b;
  color: white;
  border: none;
  border-radius: 6px;
  font-size: 12px;
  cursor: pointer;
  transition: background 0.2s;
}

.btn-clear:hover {
  background: #ee5a5a;
}

.playlist {
  flex: 1;
  overflow-y: auto;
  padding: 8px;
}

.playlist-item {
  display: flex;
  align-items: center;
  padding: 12px 16px;
  border-radius: 10px;
  cursor: pointer;
  transition: background 0.2s;
}

.playlist-item:hover {
  background: #f8f9fa;
}

.playlist-item.active {
  background: #e7f1ff;
}

.track-index {
  width: 28px;
  font-size: 13px;
  color: #999;
}

.track-title {
  flex: 1;
  font-size: 14px;
  color: #333;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.playing-icon {
  color: #4a90d9;
  font-size: 12px;
}

.empty-playlist {
  padding: 40px 20px;
  text-align: center;
  color: #999;
  font-size: 14px;
}

.controls {
  display: flex;
  justify-content: center;
  align-items: center;
  padding: 20px 30px;
  background: white;
  box-shadow: 0 -2px 10px rgba(0, 0, 0, 0.05);
  gap: 16px;
}

.btn-control {
  width: 44px;
  height: 44px;
  border: none;
  border-radius: 50%;
  background: #f8f9fa;
  font-size: 18px;
  cursor: pointer;
  transition: all 0.2s;
  display: flex;
  align-items: center;
  justify-content: center;
}

.btn-control:hover {
  background: #e9ecef;
  transform: scale(1.05);
}

.btn-control.active {
  background: #4a90d9;
}

.btn-play {
  width: 60px;
  height: 60px;
  border: none;
  border-radius: 50%;
  background: #4a90d9;
  color: white;
  font-size: 24px;
  cursor: pointer;
  transition: all 0.2s;
  display: flex;
  align-items: center;
  justify-content: center;
}

.btn-play:hover {
  background: #357abd;
  transform: scale(1.05);
}

.volume-control {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: 20px;
}

.volume-bar {
  width: 100px;
  height: 6px;
  -webkit-appearance: none;
  appearance: none;
  background: #e9ecef;
  border-radius: 3px;
  outline: none;
  cursor: pointer;
}

.volume-bar::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  width: 12px;
  height: 12px;
  background: #4a90d9;
  border-radius: 50%;
  cursor: pointer;
}
</style>
