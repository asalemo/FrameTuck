const presetData={
  "defaults": {
    "engine": "auto",
    "codec": "hevc",
    "limit": 0,
    "quality": 24,
    "format": "mkv",
    "target": 0,
    "threshold": 0,
    "speed": "standard",
    "minGain": 10,
    "tracks": {
      "audio": "all",
      "sound": "copy",
      "subtitles": "all"
    },
    "transform": {
      "fps": 0,
      "crop": "",
      "decimal": true,
      "exact": false
    }
  },
  "builtIns": {
    "archive": {
      "quality": 21,
      "threshold": 96,
      "speed": "thorough",
      "minGain": 5
    },
    "balanced": {
      "quality": 24
    },
    "compact": {
      "quality": 27,
      "speed": "fast"
    },
    "share": {
      "format": "mp4",
      "codec": "h264",
      "quality": 26,
      "speed": "fast",
      "limit": 720,
      "tracks": {
        "sound": "aac128"
      }
    },
    "mobile": {
      "format": "mp4",
      "limit": 1080,
      "quality": 23,
      "tracks": {
        "sound": "aac192"
      }
    },
    "discord": {
      "format": "mp4",
      "codec": "h264",
      "target": 20,
      "limit": 720,
      "minGain": -1,
      "tracks": {
        "sound": "aac128"
      },
      "transform": {
        "decimal": true,
        "fps": 30
      }
    },
    "av1": {
      "codec": "av1",
      "engine": "auto",
      "quality": 30,
      "limit": 1080
    },
    "webm":{"format":"webm","codec":"av1","quality":28,"tracks":{"sound":"opus128"}},
    "vp9":{"format":"webm","codec":"vp9","quality":30,"tracks":{"sound":"opus128"}},
    "mov":{"format":"mov","codec":"h264","minGain":-1,"tracks":{"sound":"aac192"}},
    "remux":{"format":"mkv","codec":"copy","minGain":-1},
    "convert": {
      "codec": "h264",
      "format": "mp4",
      "quality": 21,
      "minGain": -1,
      "tracks": {
        "sound": "aac192"
      }
    }
  }
}
