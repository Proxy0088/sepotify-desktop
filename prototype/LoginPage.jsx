import React, { useEffect, useRef, useState } from 'react';
import { ArrowLeft, ArrowRight, Check, Disc3, Mail, X } from 'lucide-react';
import MusicPixelTrail from './MusicPixelTrail';
import './login.css';

export default function LoginPage({ onClose, fa }) {
  const [email, setEmail] = useState('');
  const [inbox, setInbox] = useState(false);
  const [shown, setShown] = useState(false);
  const [error, setError] = useState('');
  const [shake, setShake] = useState(0);
  const field = useRef(null);
  const heading = useRef(null);
  const tr = (en, persian) => fa ? persian : en;
  useEffect(() => {
    const frame = requestAnimationFrame(() => setShown(true));
    const onKey = event => {
      if (event.key === 'Escape') {
        event.stopImmediatePropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener('keydown', onKey, true);
    };
  }, [onClose]);
  useEffect(() => {
    if (inbox) heading.current?.focus();
    else field.current?.focus({ preventScroll: true });
  }, [inbox, shake]);
  return <section className={`signin-screen ${shown ? 'is-shown' : ''}`} role="dialog" aria-modal="true" aria-label={tr('Sign in', 'ورود')}>
    <MusicPixelTrail gridSize={50} trailSize={0.1} maxAge={500} interpolate={5}/>
    <header className="signin-header">
      <div className="signin-brand"><Disc3 size={28} strokeWidth={1.6}/><span>sepotify.</span></div>
      <button className="signin-close" onClick={onClose} aria-label={tr('Close sign in', 'بستن ورود')}><X size={20}/></button>
    </header>
    <div className="signin-content">
      <div className="signin-art" aria-hidden="true">
        <div className="signin-record">
          <div className="signin-record-label"><Disc3 size={32} strokeWidth={1.3}/></div>
        </div>
        <div className="signin-art-caption"><span>Sepotify</span><span>{tr('Listening room', 'اتاق شنیدن')}</span></div>
      </div>
      <div className="signin-form-wrap" dir={fa ? 'rtl' : 'ltr'}>
        {inbox ? <div className="signin-state" key="inbox">
          <div className="signin-symbol"><Check size={22}/></div>
          <h1 tabIndex={-1} ref={heading}>{tr('Check your inbox', 'صندوق ورودی را ببین')}</h1>
          <p>{tr('Your sign-in link would arrive at', 'لینک ورود برای این ایمیل نمایش داده می‌شود')}</p>
          <div className="signin-address" dir="ltr"><Mail size={18}/><span>{email}</span></div>
          <p className="signin-note">{tr('Preview only. No email was sent.', 'این حالت نمایشی است. ایمیلی ارسال نشده.')}</p>
          <button className="signin-primary" onClick={onClose}>{tr('Continue as guest', 'ادامه به‌عنوان مهمان')} <ArrowRight size={18}/></button>
          <button className="signin-secondary" onClick={() => setInbox(false)}><ArrowLeft size={16}/> {tr('Change email', 'تغییر ایمیل')}</button>
        </div> : <div className="signin-state" key="email">
          <div className="signin-symbol"><Mail size={22}/></div>
          <h1>{tr('Sign in to Sepotify', 'ورود به Sepotify')}</h1>
          <p>{tr('Enter your email to preview the sign-in flow.', 'برای پیش‌نمایش ورود، ایمیلت را وارد کن.')}</p>
          <form noValidate onSubmit={event => {
            event.preventDefault();
            if (!email.trim() || !field.current?.validity.valid) {
              setError(!email.trim() ? tr('Enter your email address.', 'آدرس ایمیل را وارد کن.') : tr('Enter a valid email address.', 'آدرس ایمیل معتبر وارد کن.'));
              setShake(n => n + 1);
              field.current?.focus();
              return;
            }
            setError('');
            setInbox(true);
          }}>
            <label htmlFor="signin-email">{tr('Email address', 'آدرس ایمیل')}</label>
            <div className={`t-input-wrap ${error?'is-error':''}`}>
              <div key={shake} className={`signin-input t-input ${error?'is-error is-shaking':''}`}><Mail size={18}/><input ref={field} id="signin-email" type="email" autoComplete="email" required dir="ltr" placeholder="you@example.com" value={email} aria-invalid={!!error} aria-describedby={error?'signin-error':undefined} onChange={event => {setEmail(event.target.value);setError('');}}/></div>
              <p id="signin-error" className="t-error-msg" role={error?'alert':undefined}>{error}</p>
            </div>
            <button type="submit" className="signin-primary">{tr('Continue with email', 'ادامه با ایمیل')} <ArrowRight size={18}/></button>
          </form>
          <button className="signin-secondary" onClick={onClose}>{tr('Explore as a guest', 'گشت‌وگذار به‌عنوان مهمان')}</button>
          <p className="signin-note">{tr('Preview only. Email delivery is not connected.', 'ارسال ایمیل در این پیش‌نمایش فعال نیست.')}</p>
        </div>}
      </div>
    </div>
  </section>;
}
