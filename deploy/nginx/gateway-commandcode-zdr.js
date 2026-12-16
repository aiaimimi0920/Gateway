function header(r) {
    try {
        const values = r.rawHeadersIn.filter(h => h[0].toLowerCase() === "x-cmd-zdr");
        if (values.length === 0) return "";
        return values.length === 1 && values[0][1] === "1" ? "1" : "invalid";
    } catch (e) {
        return "invalid";
    }
}
export default {header};
