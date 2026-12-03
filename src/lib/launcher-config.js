import en from '../locales/en.json';
import tr from '../locales/tr.json';
import de from '../locales/de.json';

export const LOCALES = { en, tr, de };

export const LANG_NAMES = {
  en: 'English',
  tr: 'Türkçe',
  de: 'Deutsch',
};

export const THEMES = {
  blue: { key: 'blue', accent: '#3d7fff', accentRgb: '61,127,255', bg1: '#0e1628', bg2: '#080d1a', glow: '30,80,200' },
  violet: { key: 'violet', accent: '#8b5cf6', accentRgb: '139,92,246', bg1: '#120e28', bg2: '#0a0814', glow: '90,40,180' },
  emerald: { key: 'emerald', accent: '#10b981', accentRgb: '16,185,129', bg1: '#0a1e18', bg2: '#060f0d', glow: '10,120,80' },
  rose: { key: 'rose', accent: '#e5383b', accentRgb: '229,56,59', bg1: '#1e0e0e', bg2: '#120808', glow: '180,30,30' },
  amber: { key: 'amber', accent: '#f59e0b', accentRgb: '245,158,11', bg1: '#1a1408', bg2: '#0f0c04', glow: '160,100,10' },
  midnight: { key: 'midnight', accent: '#1e3a5f', accentRgb: '30,58,95', bg1: '#060d1a', bg2: '#020610', glow: '20,40,80' },
  neon: { key: 'neon', accent: '#ec4899', accentRgb: '236,72,153', bg1: '#1a0814', bg2: '#0f040a', glow: '200,50,130' },
  arctic: { key: 'arctic', accent: '#38bdf8', accentRgb: '56,189,248', bg1: '#081820', bg2: '#040c10', glow: '30,150,200' },
};
