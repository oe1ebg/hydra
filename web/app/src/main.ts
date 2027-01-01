import { mount } from 'svelte';
import 'rigpack-ui/tokens.css';
import App from './App.svelte';

mount(App, { target: document.getElementById('app') as HTMLElement, props: {} });
