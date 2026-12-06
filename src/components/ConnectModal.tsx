import { useEffect, useState } from 'react';
import {
  CheckCircle2,
  ExternalLink,
  Eye,
  EyeOff,
  Loader2,
  Trash2,
  X,
  XCircle,
} from 'lucide-react';
import type { Copy } from '../i18n/copy';
import {
  deleteProviderCredentials,
  openExternalUrl,
  saveProviderCredentials,
  testProviderCredentials,
} from '../api/tauri';
import type { ProviderSnapshot, SaveCredentialInput } from '../types';
import { ProviderLogo } from './ProviderLogo';

interface ConnectModalProps {
  provider: ProviderSnapshot;
  lang: 'tr' | 'en';
  copy: Copy;
  onClose: () => void;
  onUpdated: (snapshot: ProviderSnapshot) => void;
}

export function ConnectModal({
  provider,
  lang,
  copy,
  onClose,
  onUpdated,
}: ConnectModalProps) {
  const [values, setValues] = useState<Record<string, string>>(() => {
    const init: Record<string, string> = {};
    for (const f of provider.auth_fields) {
      if (f.key === 'secondary_value' && provider.saved_secondary) {
        init[f.key] = provider.saved_secondary;
      } else if (f.key === 'custom_endpoint' && provider.saved_custom_endpoint) {
        init[f.key] = provider.saved_custom_endpoint;
      } else if (f.options.length > 0) {
        init[f.key] = f.options[0].value;
      } else {
        init[f.key] = '';
      }
    }
    return init;
  });
  const [revealed, setRevealed] = useState<Record<string, boolean>>({});
  const [testing, setTesting] = useState(false);
  const [saving, setSaving] = useState(false);
  const [removing, setRemoving] = useState(false);
  const [feedback, setFeedback] = useState<{
    kind: 'ok' | 'err';
    message: string;
  } | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  const buildPayload = (): SaveCredentialInput => ({
    provider_id: provider.id,
    api_key: values.api_key ?? null,
    secondary_value: values.secondary_value ?? null,
    custom_endpoint: values.custom_endpoint ?? null,
  });

  const handleTest = async () => {
    setTesting(true);
    setFeedback(null);
    try {
      const snap = await testProviderCredentials(buildPayload());
      if (snap.status === 'ok' || snap.status === 'warning' || snap.status === 'critical') {
        const detail =
          snap.windows.length > 0
            ? `${snap.windows.length} ${copy.modalTestWindowsSuffix}`
            : snap.credits
              ? copy.modalTestCreditLoaded
              : snap.plan || copy.modalTestOk;
        setFeedback({ kind: 'ok', message: `${copy.modalTestOk} — ${detail}` });
      } else {
        setFeedback({
          kind: 'err',
          message: snap.error || copy.modalTestFail,
        });
      }
    } catch (err) {
      setFeedback({
        kind: 'err',
        message: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setTesting(false);
    }
  };

  const handleSave = async () => {
    setSaving(true);
    setFeedback(null);
    try {
      const snap = await saveProviderCredentials(buildPayload());
      onUpdated(snap);
      onClose();
    } catch (err) {
      setFeedback({
        kind: 'err',
        message: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setSaving(false);
    }
  };

  const handleRemove = async () => {
    setRemoving(true);
    setFeedback(null);
    try {
      const snap = await deleteProviderCredentials(provider.id);
      onUpdated(snap);
      onClose();
    } catch (err) {
      setFeedback({
        kind: 'err',
        message: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setRemoving(false);
    }
  };

  const hint = lang === 'en' ? provider.setup_hint_en : provider.setup_hint_tr;

  return (
    <div
      className="modal-backdrop modal-backdrop-top"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="modal-panel" role="dialog" aria-modal="true" aria-label={provider.name}>
        <div className="modal-header">
          <div className="modal-header-left">
            <ProviderLogo
              id={provider.id}
              name={provider.name}
              size={18}
              tileSize={34}
            />
            <div>
              <h2 className="modal-title">{provider.name}</h2>
              <div className="modal-subtitle">{copy.modalTitleConnect}</div>
            </div>
          </div>
          <button
            type="button"
            className="icon-btn"
            onClick={onClose}
            aria-label={copy.modalCancelBtn}
          >
            <X size={15} />
          </button>
        </div>

        <div className="modal-body">
          <div className="hint-box">
            <div>{hint}</div>
            {provider.docs_url && (
              <a
                href={provider.docs_url}
                target="_blank"
                rel="noreferrer"
                className="docs-link"
                onClick={(e) => {
                  e.preventDefault();
                  void openExternalUrl(provider.docs_url);
                }}
              >
                <span>{copy.modalDocsLink}</span>
                <ExternalLink size={12} />
              </a>
            )}
          </div>

          {provider.has_saved_credentials && provider.masked_key && (
            <div className="saved-key-banner">
              <span>
                <strong>{copy.modalSavedKey}:</strong> {provider.masked_key}
              </span>
              <span className="saved-key-note">{copy.modalKeepBlank}</span>
            </div>
          )}

          {provider.auth_fields.map((field) => {
            const label = lang === 'en' ? field.label_en : field.label_tr;
            const placeholder = lang === 'en' ? field.placeholder_en : field.placeholder_tr;
            const val = values[field.key] ?? '';
            const isShown = !!revealed[field.key];

            return (
              <div key={field.key} className="field-group">
                <label className="field-label" htmlFor={`field-${field.key}`}>
                  {label}
                </label>
                {field.options.length > 0 ? (
                  <select
                    id={`field-${field.key}`}
                    className="field-select"
                    value={val}
                    onChange={(e) =>
                      setValues((prev) => ({ ...prev, [field.key]: e.target.value }))
                    }
                  >
                    {field.options.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {lang === 'en' ? opt.label_en : opt.label_tr}
                      </option>
                    ))}
                  </select>
                ) : field.secret ? (
                  <div className="secret-input-wrap">
                    <input
                      id={`field-${field.key}`}
                      type={isShown ? 'text' : 'password'}
                      className="field-input"
                      placeholder={placeholder}
                      value={val}
                      autoComplete="off"
                      onChange={(e) =>
                        setValues((prev) => ({ ...prev, [field.key]: e.target.value }))
                      }
                    />
                    <button
                      type="button"
                      className="icon-btn secret-eye"
                      onClick={() =>
                        setRevealed((prev) => ({ ...prev, [field.key]: !prev[field.key] }))
                      }
                      aria-label="Toggle visibility"
                    >
                      {isShown ? <EyeOff size={14} /> : <Eye size={14} />}
                    </button>
                  </div>
                ) : (
                  <input
                    id={`field-${field.key}`}
                    type="text"
                    className="field-input"
                    placeholder={placeholder}
                    value={val}
                    onChange={(e) =>
                      setValues((prev) => ({ ...prev, [field.key]: e.target.value }))
                    }
                  />
                )}
              </div>
            );
          })}

          {feedback && (
            <div
              className={`inline-alert ${
                feedback.kind === 'ok' ? 'alert-ok' : 'alert-crit'
              }`}
            >
              {feedback.kind === 'ok' ? (
                <CheckCircle2 size={14} style={{ flexShrink: 0, marginTop: 1 }} />
              ) : (
                <XCircle size={14} style={{ flexShrink: 0, marginTop: 1 }} />
              )}
              <span className="alert-text">{feedback.message}</span>
            </div>
          )}
        </div>

        <div className="modal-footer">
          {provider.has_saved_credentials && (
            <button
              type="button"
              className="btn btn-danger"
              onClick={handleRemove}
              disabled={removing || saving || testing}
            >
              <Trash2 size={13} />
              {copy.modalRemoveBtn}
            </button>
          )}

          <div className="modal-footer-right">
            <button
              type="button"
              className="btn btn-subtle"
              onClick={handleTest}
              disabled={testing || saving || removing}
            >
              {testing && <Loader2 size={13} className="spin" />}
              {testing ? copy.modalTesting : copy.modalTestBtn}
            </button>
            <button
              type="button"
              className="btn btn-primary"
              onClick={handleSave}
              disabled={saving || testing || removing}
            >
              {saving && <Loader2 size={13} className="spin" />}
              {saving ? copy.modalSaving : copy.modalSaveBtn}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
