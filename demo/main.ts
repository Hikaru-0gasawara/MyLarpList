import "./clock"; // before what reads the day
import { mount } from "svelte";
import App from "../src/App.svelte";
import "../src/app.css";
import { install } from "./backend";

// The app itself, with a list in memory behind it.
install();
mount(App, { target: document.getElementById("app")! });
