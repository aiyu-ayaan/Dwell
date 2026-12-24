// Follows Firebase Authentication. It only names what it uses of Firebase, so this library does not depend on it.
import { type Login } from './login.ts';

/** `getAuth()` of `firebase/auth` fits. */
export interface FirebaseAuth {
  currentUser: { getIdToken(forceRefresh?: boolean): Promise<string> } | null;
  authStateReady(): Promise<void>;
  onIdTokenChanged(next: () => void): unknown;
}

/** `createDwell({ …, login: firebaseLogin(getAuth(app)) })` */
export const firebaseLogin = (auth: FirebaseAuth): Login => ({
  async token(fresh) {
    await auth.authStateReady(); // before this, Firebase says nobody although somebody is signed in
    return auth.currentUser ? auth.currentUser.getIdToken(fresh) : null;
  },
  onChange: changed => auth.onIdTokenChanged(() => changed()),
});
