import ai from './ai'
import app from './app'
import home from './home'
import settings from './settings'
import organize from './organize'
import rename from './rename'
import duplicates from './duplicates'
import cleanup from './cleanup'
import photos from './photos'
import logs from './logs'
import about from './about'
import type { Dict } from '../types'

// legal / legal2 体积较大，改由对应页面按需注册（见 PrivacyPolicyPage / LicenseAgreementPage）
export const fragments: Dict[] = [ai, app, home, settings, organize, rename, duplicates, cleanup, photos, logs, about]
